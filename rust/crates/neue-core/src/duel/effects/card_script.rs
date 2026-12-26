//! `core/duel/effects/CardScript.kt`: the effect vocabulary, what a card does as data in our own small words, and the
//! engine's tag on a log entry ([`FxTag`]) with its memo (`FxMemo.kt`).
//!
//! Each sealed family ([`Op`], [`Filter`], [`Cond`], [`Proc`], [`Opt`], [`Num`]) is read forgivingly, as `FxCodec.kt`'s
//! `Lenient` serializers read it: through a tree (a key given twice kept once, its first place and its last value), what
//! it knows as itself and what it does not as its `Unknown`, written back as it came. A family's word that is no object
//! is kept under `raw`. A [`Num`] that is a bare whole number is a constant, and a constant is written as one.
//!
//! Parity lanes: `fx-codec`, `fx-book`, `duel-codec` (the tag and its memo, as a duel file holds them).

use std::sync::Arc;

use crate::duel::word::Word;
use crate::json::{Element, Object};
use crate::kotlinx::{self, Config, Failure, Map, Set, Typed};
use crate::{kotlinx_class, kotlinx_enum};

use super::super::state::UNTIL_TURN;

/// `FxVocab`: the vocabulary's versions.
pub struct FxVocab;

impl FxVocab {
    /// `VERSION`: the words a script may use. A script whose `vocab` is higher is kept unread.
    pub const VERSION: i32 = 1;
    /// `ENGINE`: the engine's own version.
    pub const ENGINE: i32 = 1;

    /// `reserved(code)`: a passcode of the fictional reference cards, 900000000 to 900000999.
    #[must_use]
    pub fn reserved(code: i32) -> bool {
        (900_000_000..=900_000_999).contains(&code)
    }
}

// ---- the enums --------------------------------------------------------------------------------------------------

kotlinx_enum! {
    /// `Kind`: an effect's kind.
    pub enum Kind {
        /// `IGNITION`: spell speed 1, your Main Phase, nothing pending.
        Ignition = "IGNITION",
        /// `TRIGGER`: spell speed 1, after an event.
        Trigger = "TRIGGER",
        /// `QUICK`: spell speed 2.
        Quick = "QUICK",
        /// `ACTIVATION`: a Spell's or Trap's own activation.
        Activation = "ACTIVATION",
        /// `CONTINUOUS`: not activated.
        Continuous = "CONTINUOUS",
    }
}

kotlinx_enum! {
    /// `Where`: where a card is.
    pub enum Where {
        /// `HAND`.
        Hand = "HAND",
        /// `DECK`.
        Deck = "DECK",
        /// `EXTRA`.
        Extra = "EXTRA",
        /// `MONSTER_ZONE`.
        MonsterZone = "MONSTER_ZONE",
        /// `SPELL_ZONE`.
        SpellZone = "SPELL_ZONE",
        /// `FIELD_ZONE`.
        FieldZone = "FIELD_ZONE",
        /// `GY`.
        Gy = "GY",
        /// `BANISHED`.
        Banished = "BANISHED",
    }
}

kotlinx_enum! {
    /// `Rel`: a seat relative to the card's controller.
    pub enum Rel {
        /// `YOU`.
        You = "YOU",
        /// `THEM`.
        Them = "THEM",
        /// `ANY`.
        Any = "ANY",
    }
}

kotlinx_enum! {
    /// `Timing`.
    pub enum Timing {
        /// `IF`: never misses the timing.
        If = "IF",
        /// `WHEN`: an optional one can.
        When = "WHEN",
    }
}

kotlinx_enum! {
    /// `Event`: what a trigger waits for.
    pub enum Event {
        /// `SUMMONED`.
        Summoned = "SUMMONED",
        /// `NORMAL_SUMMONED`.
        NormalSummoned = "NORMAL_SUMMONED",
        /// `SPECIAL_SUMMONED`.
        SpecialSummoned = "SPECIAL_SUMMONED",
        /// `FLIPPED`.
        Flipped = "FLIPPED",
        /// `SENT_TO_GY`.
        SentToGy = "SENT_TO_GY",
        /// `DESTROYED`.
        Destroyed = "DESTROYED",
        /// `BANISHED`.
        Banished = "BANISHED",
        /// `ADDED_TO_HAND`.
        AddedToHand = "ADDED_TO_HAND",
        /// `DISCARDED`.
        Discarded = "DISCARDED",
        /// `DETACHED`.
        Detached = "DETACHED",
        /// `MATERIAL`.
        Material = "MATERIAL",
        /// `LEFT_FIELD`.
        LeftField = "LEFT_FIELD",
        /// `DRAWN`.
        Drawn = "DRAWN",
        /// `STANDBY`.
        Standby = "STANDBY",
        /// `END_PHASE`.
        EndPhase = "END_PHASE",
        /// `ACTIVATED`.
        Activated = "ACTIVATED",
    }
}

kotlinx_enum! {
    /// `Cause`: why an event happened.
    pub enum Cause {
        /// `COST`.
        Cost = "COST",
        /// `EFFECT`.
        Effect = "EFFECT",
        /// `MATERIAL`.
        Material = "MATERIAL",
        /// `BATTLE`.
        Battle = "BATTLE",
        /// `TRIBUTE`.
        Tribute = "TRIBUTE",
    }
}

kotlinx_enum! {
    /// `ProcKind`: a kind of summon.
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

kotlinx_enum! {
    /// `Includes`: what an activation includes, read off its steps.
    pub enum Includes {
        /// `SEARCH`.
        Search = "SEARCH",
        /// `SALVAGE`.
        Salvage = "SALVAGE",
        /// `SPECIAL_SUMMON`.
        SpecialSummon = "SPECIAL_SUMMON",
        /// `SEND_FROM_DECK`.
        SendFromDeck = "SEND_FROM_DECK",
        /// `DRAW`.
        Draw = "DRAW",
        /// `DESTROY`.
        Destroy = "DESTROY",
        /// `BANISH`.
        Banish = "BANISH",
        /// `RETURN`.
        Return = "RETURN",
        /// `NEGATE`.
        Negate = "NEGATE",
        /// `DISCARD`.
        Discard = "DISCARD",
    }
}

kotlinx_enum! {
    /// `Area`: areas of the table.
    pub enum Area {
        /// `HAND`.
        Hand = "HAND",
        /// `DECK`.
        Deck = "DECK",
        /// `EXTRA`.
        Extra = "EXTRA",
        /// `GY`.
        Gy = "GY",
        /// `BANISHED`.
        Banished = "BANISHED",
        /// `MONSTERS`: the Main and Extra Monster Zones.
        Monsters = "MONSTERS",
        /// `SPELLS`: the Spell & Trap Zones and the Field Zone.
        Spells = "SPELLS",
        /// `FIELD`: all of them.
        Field = "FIELD",
        /// `MATERIALS`: the Xyz materials beneath the seat's monsters.
        Materials = "MATERIALS",
    }
}

kotlinx_enum! {
    /// `CardType`.
    pub enum CardType {
        /// `MONSTER`.
        Monster = "MONSTER",
        /// `SPELL`.
        Spell = "SPELL",
        /// `TRAP`.
        Trap = "TRAP",
    }
}

kotlinx_enum! {
    /// `CardFrame`: what a card's frame says it is.
    pub enum CardFrame {
        /// `NORMAL`.
        Normal = "NORMAL",
        /// `EFFECT`.
        Effect = "EFFECT",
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
        /// `TUNER`.
        Tuner = "TUNER",
        /// `TOKEN`.
        Token = "TOKEN",
    }
}

kotlinx_enum! {
    /// `Stat`: a card's stat.
    pub enum Stat {
        /// `LEVEL`.
        Level = "LEVEL",
        /// `RANK`.
        Rank = "RANK",
        /// `LINK`.
        Link = "LINK",
        /// `ATK`.
        Atk = "ATK",
        /// `DEF`.
        Def = "DEF",
        /// `NAME`.
        Name = "NAME",
        /// `ATTRIBUTE`.
        Attribute = "ATTRIBUTE",
        /// `RACE`.
        Race = "RACE",
    }
}

kotlinx_enum! {
    /// `Join`: how a step joins the one before it.
    pub enum Join {
        /// `AND`: at the same time, both or neither.
        And = "AND",
        /// `AND_IF_YOU_DO`.
        AndIfYouDo = "AND_IF_YOU_DO",
        /// `THEN`.
        Then = "THEN",
        /// `ALSO`.
        Also = "ALSO",
        /// `WITH`.
        With = "WITH",
    }
}

kotlinx_enum! {
    /// `Dest`: where a move takes a card.
    pub enum Dest {
        /// `HAND`.
        Hand = "HAND",
        /// `DECK_TOP`.
        DeckTop = "DECK_TOP",
        /// `DECK_BOTTOM`.
        DeckBottom = "DECK_BOTTOM",
        /// `DECK_SHUFFLED`.
        DeckShuffled = "DECK_SHUFFLED",
        /// `EXTRA`.
        Extra = "EXTRA",
        /// `GY`.
        Gy = "GY",
        /// `BANISHED`.
        Banished = "BANISHED",
        /// `MONSTER_ZONE`.
        MonsterZone = "MONSTER_ZONE",
        /// `SPELL_ZONE`.
        SpellZone = "SPELL_ZONE",
        /// `FIELD_ZONE`.
        FieldZone = "FIELD_ZONE",
    }
}

kotlinx_enum! {
    /// `Pos`: a monster's position as it is summoned.
    pub enum Pos {
        /// `ATTACK`.
        Attack = "ATTACK",
        /// `DEFENSE`.
        Defense = "DEFENSE",
        /// `SET`.
        Set = "SET",
        /// `EITHER`: face-up, its controller's choice.
        Either = "EITHER",
    }
}

kotlinx_enum! {
    /// `LevelRule`: a Ritual Summon's Tributes.
    pub enum LevelRule {
        /// `EQUAL`.
        Equal = "EQUAL",
        /// `AT_LEAST`.
        AtLeast = "AT_LEAST",
    }
}

kotlinx_enum! {
    /// `NegWhat`.
    pub enum NegWhat {
        /// `ACTIVATION`.
        Activation = "ACTIVATION",
        /// `EFFECT`.
        Effect = "EFFECT",
    }
}

kotlinx_enum! {
    /// `LinkRef`: which chain link a negation means.
    pub enum LinkRef {
        /// `ANSWERED`.
        Answered = "ANSWERED",
        /// `NEWEST`.
        Newest = "NEWEST",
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
    /// `Cmp`.
    pub enum Cmp {
        /// `GE`.
        Ge = "GE",
        /// `LE`.
        Le = "LE",
        /// `EQ`.
        Eq = "EQ",
        /// `GT`.
        Gt = "GT",
        /// `LT`.
        Lt = "LT",
        /// `NE`.
        Ne = "NE",
    }
}

kotlinx_enum! {
    /// `core/model/Attribute`, as the vocabulary names it.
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

// ---- the classes ------------------------------------------------------------------------------------------------

kotlinx_class! {
    /// `CardScript`: one card's effects. Its facts are never here: they come from the pool.
    #[derive(Debug, Clone, PartialEq)]
    pub struct CardScript {
        /// `card`: its canonical passcode.
        "card" => pub card: i32,
        /// `vocab`.
        "vocab" => pub vocab: i32 = FxVocab::VERSION,
        /// `name`.
        "name" => pub name: String,
        /// `text`: 12 hex of the printed text's SHA-256.
        "text" => pub text: String = String::new(),
        /// `alsoNamed`: "always treated as an X card".
        "alsoNamed" => pub also_named: Vec<String> = Vec::new(),
        /// `summon`.
        "summon" => pub summon: Option<SummonRule> = None,
        /// `effects`.
        "effects" => pub effects: Vec<Effect> = Vec::new(),
        /// `unsupported`.
        "unsupported" => pub unsupported: Vec<String> = Vec::new(),
        /// `notes`.
        "notes" => pub notes: String = String::new(),
        /// `source`: 12 hex of the source it was compiled from.
        "source" => pub source: String = String::new(),
    }
}

impl CardScript {
    /// `effect(id)`.
    #[must_use]
    pub fn effect(&self, id: &str) -> Option<&Effect> {
        self.effects.iter().find(|e| e.id == id)
    }
}

kotlinx_class! {
    /// `Effect`: one effect of a card.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Effect {
        /// `id`.
        "id" => pub id: Word,
        /// `label`.
        "label" => pub label: Word = Word::default(),
        /// `kind`.
        "kind" => pub kind: Kind,
        /// `from`.
        "from" => pub from: Set<Where> = Set(Vec::new()),
        /// `trigger`.
        "trigger" => pub trigger: Option<Trigger> = None,
        /// `respond`.
        "respond" => pub respond: Option<Respond> = None,
        /// `opt`.
        "opt" => pub opt: Option<Opt> = None,
        /// `condition`.
        "condition" => pub condition: Option<Cond> = None,
        /// `cost`.
        "cost" => pub cost: Vec<Step> = Vec::new(),
        /// `targets`.
        "targets" => pub targets: Vec<Pick> = Vec::new(),
        /// `does`.
        "does" => pub does: Vec<Step> = Vec::new(),
        /// `leaves`: "you cannot … the turn you activate this".
        "leaves" => pub leaves: Vec<Restriction> = Vec::new(),
        /// `sameTurn`.
        "sameTurn" => pub same_turn: bool = false,
    }
}

impl Effect {
    /// An effect of `kind` named `id`, with nothing else: what a test builds by hand.
    #[must_use]
    pub fn of(id: &str, kind: Kind) -> Self {
        Self {
            id: id.into(),
            label: Word::default(),
            kind,
            from: Set(Vec::new()),
            trigger: None,
            respond: None,
            opt: None,
            condition: None,
            cost: Vec::new(),
            targets: Vec::new(),
            does: Vec::new(),
            leaves: Vec::new(),
            same_turn: false,
        }
    }
}

kotlinx_class! {
    /// `Trigger`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Trigger {
        /// `on`.
        "on" => pub on: On,
        /// `self`.
        "self" => pub self_: bool = true,
        /// `about`.
        "about" => pub about: Option<Filter> = None,
        /// `timing`.
        "timing" => pub timing: Timing = Timing::If,
        /// `optional`: "you can".
        "optional" => pub optional: bool = true,
    }
}

kotlinx_class! {
    /// `On`: an event a trigger waits for.
    #[derive(Debug, Clone, PartialEq)]
    pub struct On {
        /// `event`.
        "event" => pub event: Event,
        /// `from`.
        "from" => pub from: Option<Where> = None,
        /// `cause`.
        "cause" => pub cause: Option<Cause> = None,
        /// `summon`.
        "summon" => pub summon: Vec<ProcKind> = Vec::new(),
    }
}

kotlinx_class! {
    /// `Respond`: what a Quick Effect answers.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Respond {
        /// `seat`.
        "seat" => pub seat: Rel = Rel::Any,
        /// `about`.
        "about" => pub about: Option<Filter> = None,
        /// `includes`.
        "includes" => pub includes: Vec<Includes> = Vec::new(),
    }
}

kotlinx_class! {
    /// `Spot`: a seat and an area.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Spot {
        /// `rel`.
        "rel" => pub rel: Rel = Rel::You,
        /// `area`.
        "area" => pub area: Area,
    }
}

impl Spot {
    /// A spot.
    #[must_use]
    pub const fn new(rel: Rel, area: Area) -> Self {
        Self { rel, area }
    }
}

kotlinx_class! {
    /// `Pick`: choosing cards, and saying which.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Pick {
        /// `n`.
        "n" => pub n: i32 = 1,
        /// `upTo`.
        "upTo" => pub up_to: bool = false,
        /// `from`.
        "from" => pub from: Vec<Spot> = Vec::new(),
        /// `where`.
        "where" => pub where_: Filter = Filter::Any,
        /// `who`: who chooses.
        "who" => pub who: Rel = Rel::You,
        /// `ref`.
        "ref" => pub ref_: Option<String> = None,
        /// `bind`.
        "bind" => pub bind: Option<Word> = None,
        /// `top`: the top `n` of the Deck.
        "top" => pub top: bool = false,
        /// `all`: every card that matches.
        "all" => pub all: bool = false,
        /// `faceDown`: face-down banished cards may be picked too.
        "faceDown" => pub face_down: bool = false,
    }
}

impl Default for Pick {
    fn default() -> Self {
        Self {
            n: 1,
            up_to: false,
            from: Vec::new(),
            where_: Filter::Any,
            who: Rel::You,
            ref_: None,
            bind: None,
            top: false,
            all: false,
            face_down: false,
        }
    }
}

impl Pick {
    /// `SELF`.
    pub const SELF: &'static str = "self";
    /// `TARGETS`.
    pub const TARGETS: &'static str = "targets";
    /// `MOST`: the most cards one pick may take.
    pub const MOST: i32 = 60;

    /// A pick of the cards bound to `name`.
    #[must_use]
    pub fn of_ref(name: &str) -> Self {
        Self { ref_: Some(name.to_string()), ..Self::default() }
    }
}

kotlinx_class! {
    /// `Span`: a closed range, either end open when none.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Span {
        /// `min`.
        "min" => pub min: Option<i32> = None,
        /// `max`.
        "max" => pub max: Option<i32> = None,
    }
}

impl Span {
    /// `contains(v)`.
    #[must_use]
    pub fn contains(&self, v: i32) -> bool {
        self.min.is_none_or(|m| v >= m) && self.max.is_none_or(|m| v <= m)
    }
}

kotlinx_class! {
    /// `Step`: one step of an effect, and how it joins the one before it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Step {
        /// `op`.
        "op" => pub op: Op,
        /// `link`.
        "link" => pub link: Join = Join::And,
    }
}

impl Step {
    /// A step joined by `link`.
    #[must_use]
    pub const fn new(op: Op, link: Join) -> Self {
        Self { op, link }
    }
}

kotlinx_class! {
    /// `Restriction`: a lock.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Restriction {
        /// `ban`.
        "ban" => pub ban: Ban,
        /// `except`.
        "except" => pub except: Option<Filter> = None,
        /// `seat`.
        "seat" => pub seat: Rel = Rel::You,
        /// `until`.
        "until" => pub until: String = UNTIL_TURN.to_string(),
    }
}

kotlinx_class! {
    /// `SummonRule`: how a monster is summoned, beyond what its frame says.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SummonRule {
        /// `normal`.
        "normal" => pub normal: bool = true,
        /// `mustFirstBe`.
        "mustFirstBe" => pub must_first_be: Option<ProcKind> = None,
        /// `procs`.
        "procs" => pub procs: Vec<Proc> = Vec::new(),
        /// `oncePerTurn`.
        "oncePerTurn" => pub once_per_turn: bool = false,
        /// `tributes`.
        "tributes" => pub tributes: Option<i32> = None,
    }
}

impl Default for SummonRule {
    fn default() -> Self {
        Self { normal: true, must_first_be: None, procs: Vec::new(), once_per_turn: false, tributes: None }
    }
}

kotlinx_class! {
    /// `Mat`: materials.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Mat {
        /// `n`.
        "n" => pub n: i32 = 1,
        /// `where`.
        "where" => pub where_: Filter = Filter::Any,
        /// `upTo`.
        "upTo" => pub up_to: bool = false,
        /// `more`.
        "more" => pub more: bool = false,
    }
}

impl Mat {
    /// `least`.
    #[must_use]
    pub fn least(&self) -> i32 {
        if self.up_to { 1 } else { self.n }
    }

    /// `most`.
    #[must_use]
    pub fn most(&self) -> i32 {
        if self.more { i32::MAX } else { self.n }
    }
}

// ---- the sealed families ----------------------------------------------------------------------------------------

/// A data object's fields: none, with every other key unknown to it.
fn nothing(rest: &Element, config: &Config) -> Result<(), Failure> {
    for (key, _) in kotlinx::object(rest)?.entries() {
        kotlinx::unknown(key, config)?;
    }
    Ok(())
}

fn no_fields() -> Element {
    Element::Object(Object::default())
}

/// `Lenient.read`: what `known` reads from the tree, else the unknown: the object as it came, a word that is no object
/// under `raw`.
///
/// # Errors
///
/// It is no tree: a comma is missing in it.
pub(super) fn lenient<T>(
    element: &Element,
    config: &Config,
    known: impl Fn(&str, &Element, &Config) -> Result<T, Failure>,
    unknown: impl Fn(Object) -> T,
) -> Result<T, Failure> {
    let tree = kotlinx::as_tree(element)?;
    let config = &Config { tree: true, ..*config };
    let read = kotlinx::discriminated(&tree, config).and_then(|(kind, rest, config)| known(&kind, &rest, &config));
    Ok(read.unwrap_or_else(|_| {
        unknown(match tree {
            Element::Object(object) => object,
            other => {
                let mut kept = Object::default();
                kept.put(super::fx_codec::RAW, other);
                kept
            }
        })
    }))
}

/// What a newer build wrote, written back: what was no object goes out of the one it is kept in ([`super::fx_codec::RAW`]).
pub(crate) fn as_it_came(raw: &Object) -> Element {
    let bare = raw.get(super::fx_codec::RAW).filter(|_| raw.keys().count() == 1);
    match bare.filter(|bare| !matches!(bare, Element::Object(_))) {
        Some(bare) => bare.clone(),
        None => Element::Object(raw.clone()),
    }
}

kotlinx_class! {
    /// A `"?"`: a newer build's word, kept as written.
    #[derive(Debug, Clone, PartialEq)]
    struct Kept {
        "raw" => raw: Object = Object::default(),
    }
}

pub(super) fn kept(rest: &Element, config: &Config) -> Result<Object, Failure> {
    Kept::read(rest, config).map(|k| k.raw)
}

pub(super) fn written(kind: &str, fields: Element, config: &Config) -> Result<Element, Failure> {
    kotlinx::with_discriminator(kind, fields, config)
}

/// The payloads of [`Opt`]'s subclasses.
pub mod opt {
    use crate::kotlinx_class;

    kotlinx_class! {
        /// `Opt.ByName`: "only once per turn by name".
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct ByName {
            /// `times`.
            "times" => pub times: i32 = 1,
            /// `group`.
            "group" => pub group: Option<String> = None,
            /// `activate`: "you can only activate".
            "activate" => pub activate: bool = false,
        }
    }
}

impl opt::ByName {
    /// `refunds`: whether a negated activation gives the use back.
    #[must_use]
    pub fn refunds(&self) -> bool {
        self.activate || self.group.as_deref() == Some(Opt::CARD)
    }
}

/// `Opt`: once-per-turn rules, counted at activation.
#[derive(Debug, Clone, PartialEq)]
pub enum Opt {
    /// `name`.
    ByName(opt::ByName),
    /// `copy`: this copy, while it stays where it is.
    PerCopy,
    /// `duel`: once per Duel, by name.
    PerDuel,
    /// `?`.
    Unknown(Object),
}

impl Opt {
    /// `CARD`: "you can only activate 1 X per turn".
    pub const CARD: &'static str = "card";

    /// `Opt.ByName()` with its defaults.
    #[must_use]
    pub fn by_name() -> Self {
        Self::ByName(opt::ByName { times: 1, group: None, activate: false })
    }
}

impl Typed for Opt {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        lenient(
            element,
            config,
            |kind, rest, config| match kind {
                "name" => opt::ByName::read(rest, config).map(Self::ByName),
                "copy" => nothing(rest, config).map(|()| Self::PerCopy),
                "duel" => nothing(rest, config).map(|()| Self::PerDuel),
                "?" => kept(rest, config).map(Self::Unknown),
                other => Err(Failure::new(format!("{other:?} is no rule"))),
            },
            Self::Unknown,
        )
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        match self {
            Self::ByName(o) => written("name", o.write(config)?, config),
            Self::PerCopy => written("copy", no_fields(), config),
            Self::PerDuel => written("duel", no_fields(), config),
            Self::Unknown(raw) => Ok(as_it_came(raw)),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        crate::kotlinx_kinds!(
            maker,
            "name": opt::ByName,
            "copy",
            "duel",
        )
    }
}

/// The payloads of [`Filter`]'s subclasses.
pub mod filter {
    use super::{CardAttribute, CardFrame, CardType, Filter, Rel, Span, Stat};
    use crate::kotlinx::Set;
    use crate::kotlinx_class;

    kotlinx_class! {
        /// `Filter.Name`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Name {
            /// `card`.
            "card" => pub card: i32,
        }
    }
    kotlinx_class! {
        /// `Filter.NameHas`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct NameHas {
            /// `word`.
            "word" => pub word: String,
        }
    }
    kotlinx_class! {
        /// `Filter.Kind`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Kind {
            /// `type`.
            "type" => pub type_: CardType,
            /// `sub`.
            "sub" => pub sub: Option<String> = None,
        }
    }
    kotlinx_class! {
        /// `Filter.Frame`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Frame {
            /// `frame`.
            "frame" => pub frame: CardFrame,
        }
    }
    kotlinx_class! {
        /// `Filter.Attribute`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Attribute {
            /// `any`.
            "any" => pub any: Set<CardAttribute>,
        }
    }
    kotlinx_class! {
        /// `Filter.Race`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Race {
            /// `any`.
            "any" => pub any: Set<String>,
        }
    }
    kotlinx_class! {
        /// A span: `Filter.Level`, `Rank`, `LinkRating`, `Atk` and `Def`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Spanned {
            /// `span`.
            "span" => pub span: Span,
        }
    }
    kotlinx_class! {
        /// `Filter.Controller`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Controller {
            /// `rel`.
            "rel" => pub rel: Rel,
        }
    }
    kotlinx_class! {
        /// `Filter.Same`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Same {
            /// `stat`.
            "stat" => pub stat: Stat,
            /// `ref`.
            "ref" => pub ref_: String,
        }
    }
    kotlinx_class! {
        /// `Filter.Lowest` and `Filter.Highest`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Extreme {
            /// `stat`.
            "stat" => pub stat: Stat,
        }
    }
    kotlinx_class! {
        /// `Filter.All`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct All {
            /// `all`.
            "all" => pub all: Vec<Filter>,
        }
    }
    kotlinx_class! {
        /// `Filter.AnyOf`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct AnyOf {
            /// `any`.
            "any" => pub any: Vec<Filter>,
        }
    }
    kotlinx_class! {
        /// `Filter.Not`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Not {
            /// `not`.
            "not" => pub not: Box<Filter>,
        }
    }
    kotlinx_class! {
        /// `Filter.Declared`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Declared {
            /// `ref`.
            "ref" => pub ref_: String,
        }
    }
}

/// `Filter`: which cards, judged through the eyes of the game.
#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    /// `any`.
    Any,
    /// `self`.
    Itself,
    /// `not-self`.
    NotSelf,
    /// `name`: this card by name.
    Name(filter::Name),
    /// `name-has`: an archetype by name.
    NameHas(filter::NameHas),
    /// `kind`.
    Kind(filter::Kind),
    /// `frame`.
    Frame(filter::Frame),
    /// `attribute`.
    Attribute(filter::Attribute),
    /// `race`.
    Race(filter::Race),
    /// `level`.
    Level(filter::Spanned),
    /// `rank`.
    Rank(filter::Spanned),
    /// `link`.
    LinkRating(filter::Spanned),
    /// `atk`.
    Atk(filter::Spanned),
    /// `def`.
    Def(filter::Spanned),
    /// `face-up`.
    FaceUp,
    /// `face-down`.
    FaceDown,
    /// `controller`.
    Controller(filter::Controller),
    /// `same`.
    Same(filter::Same),
    /// `lowest`.
    Lowest(filter::Extreme),
    /// `highest`.
    Highest(filter::Extreme),
    /// `all`.
    All(filter::All),
    /// `any-of`.
    AnyOf(filter::AnyOf),
    /// `not`.
    Not(filter::Not),
    /// `declared`.
    Declared(filter::Declared),
    /// `?`: matches nothing.
    Unknown(Object),
}

fn read_filter(kind: &str, rest: &Element, config: &Config) -> Result<Filter, Failure> {
    use filter as f;
    Ok(match kind {
        "any" => nothing(rest, config).map(|()| Filter::Any)?,
        "self" => nothing(rest, config).map(|()| Filter::Itself)?,
        "not-self" => nothing(rest, config).map(|()| Filter::NotSelf)?,
        "name" => Filter::Name(f::Name::read(rest, config)?),
        "name-has" => Filter::NameHas(f::NameHas::read(rest, config)?),
        "kind" => Filter::Kind(f::Kind::read(rest, config)?),
        "frame" => Filter::Frame(f::Frame::read(rest, config)?),
        "attribute" => Filter::Attribute(f::Attribute::read(rest, config)?),
        "race" => Filter::Race(f::Race::read(rest, config)?),
        "level" => Filter::Level(f::Spanned::read(rest, config)?),
        "rank" => Filter::Rank(f::Spanned::read(rest, config)?),
        "link" => Filter::LinkRating(f::Spanned::read(rest, config)?),
        "atk" => Filter::Atk(f::Spanned::read(rest, config)?),
        "def" => Filter::Def(f::Spanned::read(rest, config)?),
        "face-up" => nothing(rest, config).map(|()| Filter::FaceUp)?,
        "face-down" => nothing(rest, config).map(|()| Filter::FaceDown)?,
        "controller" => Filter::Controller(f::Controller::read(rest, config)?),
        "same" => Filter::Same(f::Same::read(rest, config)?),
        "lowest" => Filter::Lowest(f::Extreme::read(rest, config)?),
        "highest" => Filter::Highest(f::Extreme::read(rest, config)?),
        "all" => Filter::All(f::All::read(rest, config)?),
        "any-of" => Filter::AnyOf(f::AnyOf::read(rest, config)?),
        "not" => Filter::Not(f::Not::read(rest, config)?),
        "declared" => Filter::Declared(f::Declared::read(rest, config)?),
        "?" => Filter::Unknown(kept(rest, config)?),
        other => return Err(Failure::new(format!("{other:?} is no filter"))),
    })
}

impl Typed for Filter {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        lenient(element, config, read_filter, Self::Unknown)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let (kind, fields) = match self {
            Self::Any => ("any", no_fields()),
            Self::Itself => ("self", no_fields()),
            Self::NotSelf => ("not-self", no_fields()),
            Self::Name(f) => ("name", f.write(config)?),
            Self::NameHas(f) => ("name-has", f.write(config)?),
            Self::Kind(f) => ("kind", f.write(config)?),
            Self::Frame(f) => ("frame", f.write(config)?),
            Self::Attribute(f) => ("attribute", f.write(config)?),
            Self::Race(f) => ("race", f.write(config)?),
            Self::Level(f) => ("level", f.write(config)?),
            Self::Rank(f) => ("rank", f.write(config)?),
            Self::LinkRating(f) => ("link", f.write(config)?),
            Self::Atk(f) => ("atk", f.write(config)?),
            Self::Def(f) => ("def", f.write(config)?),
            Self::FaceUp => ("face-up", no_fields()),
            Self::FaceDown => ("face-down", no_fields()),
            Self::Controller(f) => ("controller", f.write(config)?),
            Self::Same(f) => ("same", f.write(config)?),
            Self::Lowest(f) => ("lowest", f.write(config)?),
            Self::Highest(f) => ("highest", f.write(config)?),
            Self::All(f) => ("all", f.write(config)?),
            Self::AnyOf(f) => ("any-of", f.write(config)?),
            Self::Not(f) => ("not", f.write(config)?),
            Self::Declared(f) => ("declared", f.write(config)?),
            Self::Unknown(raw) => return Ok(as_it_came(raw)),
        };
        written(kind, fields, config)
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        use filter as f;
        crate::kotlinx_kinds!(
            maker,
            "any",
            "self",
            "not-self",
            "name": f::Name,
            "name-has": f::NameHas,
            "kind": f::Kind,
            "frame": f::Frame,
            "attribute": f::Attribute,
            "race": f::Race,
            "level": f::Spanned,
            "rank": f::Spanned,
            "link": f::Spanned,
            "atk": f::Spanned,
            "def": f::Spanned,
            "face-up",
            "face-down",
            "controller": f::Controller,
            "same": f::Same,
            "lowest": f::Extreme,
            "highest": f::Extreme,
            "all": f::All,
            "any-of": f::AnyOf,
            "not": f::Not,
            "declared": f::Declared,
        )
    }
}

impl<T: Typed> Typed for Box<T> {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        T::read(element, config).map(Box::new)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        (**self).write(config)
    }

    fn same(&self, other: &Self) -> bool {
        (**self).same(other)
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        T::samples(maker)
    }
}

/// The payloads of [`Num`]'s subclasses.
pub mod num {
    use super::{Filter, Pick, Spot, Stat};
    use crate::kotlinx_class;

    kotlinx_class! {
        /// `Num.Const`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Const {
            /// `n`.
            "n" => pub n: i32,
        }
    }
    kotlinx_class! {
        /// `Num.Count`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Count {
            /// `from`.
            "from" => pub from: Vec<Spot>,
            /// `where`.
            "where" => pub where_: Filter = Filter::Any,
        }
    }
    kotlinx_class! {
        /// `Num.Of`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Of {
            /// `stat`.
            "stat" => pub stat: Stat,
            /// `ref`.
            "ref" => pub ref_: String = Pick::SELF.to_string(),
        }
    }
}

/// `Num`: a constant, a count of cards, or a bound card's stat.
#[derive(Debug, Clone, PartialEq)]
pub enum Num {
    /// `const`: written as a bare number.
    Const(i32),
    /// `count`.
    Count(num::Count),
    /// `of`.
    Of(num::Of),
    /// `?`.
    Unknown(Object),
}

impl Typed for Num {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        // A bare whole number is a constant: `(element as? JsonPrimitive)?.takeIf { !it.isString }?.intOrNull`.
        if let Element::Primitive { is_string: false, .. } = element
            && let Some(n) = element.int_or_null()
        {
            return Ok(Self::Const(n));
        }
        lenient(
            element,
            config,
            |kind, rest, config| match kind {
                "const" => num::Const::read(rest, config).map(|c| Self::Const(c.n)),
                "count" => num::Count::read(rest, config).map(Self::Count),
                "of" => num::Of::read(rest, config).map(Self::Of),
                "?" => kept(rest, config).map(Self::Unknown),
                other => Err(Failure::new(format!("{other:?} is no number"))),
            },
            Self::Unknown,
        )
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        match self {
            Self::Const(n) => Ok(Element::literal(n.to_string())),
            Self::Count(c) => written("count", c.write(config)?, config),
            Self::Of(o) => written("of", o.write(config)?, config),
            Self::Unknown(raw) => Ok(as_it_came(raw)),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        crate::kotlinx_kinds!(
            maker,
            "const": num::Const,
            "count": num::Count,
            "of": num::Of,
        )
    }
}

/// The payloads of [`Cond`]'s subclasses.
pub mod cond {
    use super::{Cmp, Cond, Event, Filter, Includes, Num, Rel, Spot};
    use crate::board::board_card::DuelPhase;
    use crate::kotlinx::Set;
    use crate::kotlinx_class;

    kotlinx_class! {
        /// `Cond.Controls`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Controls {
            /// `where`.
            "where" => pub where_: Filter = Filter::Any,
            /// `n`.
            "n" => pub n: Num = Num::Const(1),
            /// `seat`.
            "seat" => pub seat: Rel = Rel::You,
        }
    }
    kotlinx_class! {
        /// `Cond.NoMonsters`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct NoMonsters {
            /// `seat`.
            "seat" => pub seat: Rel = Rel::You,
        }
    }
    kotlinx_class! {
        /// `Cond.Count`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Count {
            /// `from`.
            "from" => pub from: Vec<Spot>,
            /// `where`.
            "where" => pub where_: Filter = Filter::Any,
            /// `cmp`.
            "cmp" => pub cmp: Cmp = Cmp::Ge,
            /// `n`.
            "n" => pub n: Num = Num::Const(1),
        }
    }
    kotlinx_class! {
        /// `Cond.Phase`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Phase {
            /// `any`.
            "any" => pub any: Set<DuelPhase>,
        }
    }
    kotlinx_class! {
        /// `Cond.Turn`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Turn {
            /// `whose`.
            "whose" => pub whose: Rel,
        }
    }
    kotlinx_class! {
        /// `Cond.Newest`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Newest {
            /// `seat`.
            "seat" => pub seat: Rel = Rel::Any,
            /// `about`.
            "about" => pub about: Option<Filter> = None,
            /// `includes`.
            "includes" => pub includes: Vec<Includes> = Vec::new(),
        }
    }
    kotlinx_class! {
        /// `Cond.ThisTurn`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct ThisTurn {
            /// `event`.
            "event" => pub event: Event,
        }
    }
    kotlinx_class! {
        /// `Cond.Lp`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Lp {
            /// `seat`.
            "seat" => pub seat: Rel = Rel::You,
            /// `cmp`.
            "cmp" => pub cmp: Cmp = Cmp::Ge,
            /// `n`.
            "n" => pub n: Num,
        }
    }
    kotlinx_class! {
        /// `Cond.Compare`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Compare {
            /// `left`.
            "left" => pub left: Num,
            /// `cmp`.
            "cmp" => pub cmp: Cmp,
            /// `right`.
            "right" => pub right: Num,
        }
    }
    kotlinx_class! {
        /// `Cond.All`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct All {
            /// `all`.
            "all" => pub all: Vec<Cond>,
        }
    }
    kotlinx_class! {
        /// `Cond.AnyOf`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct AnyOf {
            /// `any`.
            "any" => pub any: Vec<Cond>,
        }
    }
    kotlinx_class! {
        /// `Cond.Not`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Not {
            /// `not`.
            "not" => pub not: Box<Cond>,
        }
    }
}

/// `Cond`: a condition.
#[derive(Debug, Clone, PartialEq)]
pub enum Cond {
    /// `controls`.
    Controls(cond::Controls),
    /// `no-monsters`.
    NoMonsters(cond::NoMonsters),
    /// `count`.
    Count(cond::Count),
    /// `phase`.
    Phase(cond::Phase),
    /// `turn`.
    Turn(cond::Turn),
    /// `chain-empty`.
    ChainEmpty,
    /// `newest`.
    Newest(cond::Newest),
    /// `this-turn`.
    ThisTurn(cond::ThisTurn),
    /// `lp`.
    Lp(cond::Lp),
    /// `compare`.
    Compare(cond::Compare),
    /// `all`.
    All(cond::All),
    /// `any-of`.
    AnyOf(cond::AnyOf),
    /// `not`.
    Not(cond::Not),
    /// `?`: never holds.
    Unknown(Object),
}

fn read_cond(kind: &str, rest: &Element, config: &Config) -> Result<Cond, Failure> {
    use cond as c;
    Ok(match kind {
        "controls" => Cond::Controls(c::Controls::read(rest, config)?),
        "no-monsters" => Cond::NoMonsters(c::NoMonsters::read(rest, config)?),
        "count" => Cond::Count(c::Count::read(rest, config)?),
        "phase" => Cond::Phase(c::Phase::read(rest, config)?),
        "turn" => Cond::Turn(c::Turn::read(rest, config)?),
        "chain-empty" => nothing(rest, config).map(|()| Cond::ChainEmpty)?,
        "newest" => Cond::Newest(c::Newest::read(rest, config)?),
        "this-turn" => Cond::ThisTurn(c::ThisTurn::read(rest, config)?),
        "lp" => Cond::Lp(c::Lp::read(rest, config)?),
        "compare" => Cond::Compare(c::Compare::read(rest, config)?),
        "all" => Cond::All(c::All::read(rest, config)?),
        "any-of" => Cond::AnyOf(c::AnyOf::read(rest, config)?),
        "not" => Cond::Not(c::Not::read(rest, config)?),
        "?" => Cond::Unknown(kept(rest, config)?),
        other => return Err(Failure::new(format!("{other:?} is no condition"))),
    })
}

impl Typed for Cond {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        lenient(element, config, read_cond, Self::Unknown)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let (kind, fields) = match self {
            Self::Controls(c) => ("controls", c.write(config)?),
            Self::NoMonsters(c) => ("no-monsters", c.write(config)?),
            Self::Count(c) => ("count", c.write(config)?),
            Self::Phase(c) => ("phase", c.write(config)?),
            Self::Turn(c) => ("turn", c.write(config)?),
            Self::ChainEmpty => ("chain-empty", no_fields()),
            Self::Newest(c) => ("newest", c.write(config)?),
            Self::ThisTurn(c) => ("this-turn", c.write(config)?),
            Self::Lp(c) => ("lp", c.write(config)?),
            Self::Compare(c) => ("compare", c.write(config)?),
            Self::All(c) => ("all", c.write(config)?),
            Self::AnyOf(c) => ("any-of", c.write(config)?),
            Self::Not(c) => ("not", c.write(config)?),
            Self::Unknown(raw) => return Ok(as_it_came(raw)),
        };
        written(kind, fields, config)
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        use cond as c;
        crate::kotlinx_kinds!(
            maker,
            "controls": c::Controls,
            "no-monsters": c::NoMonsters,
            "count": c::Count,
            "phase": c::Phase,
            "turn": c::Turn,
            "chain-empty",
            "newest": c::Newest,
            "this-turn": c::ThisTurn,
            "lp": c::Lp,
            "compare": c::Compare,
            "all": c::All,
            "any-of": c::AnyOf,
            "not": c::Not,
        )
    }
}

/// The payloads of [`Proc`]'s subclasses.
pub mod proc_ {
    use super::{Cond, Filter, Mat, Opt, Pos, Step, Where};
    use crate::kotlinx_class;

    kotlinx_class! {
        /// `Proc.Fusion`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Fusion {
            /// `materials`.
            "materials" => pub materials: Vec<Mat>,
        }
    }
    kotlinx_class! {
        /// `Proc.Synchro`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Synchro {
            /// `tuner`.
            "tuner" => pub tuner: Mat,
            /// `others`.
            "others" => pub others: Mat,
        }
    }
    kotlinx_class! {
        /// `Proc.Xyz`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Xyz {
            /// `n`.
            "n" => pub n: i32 = 2,
            /// `each`.
            "each" => pub each: Filter = Filter::Any,
            /// `max`.
            "max" => pub max: Option<i32> = None,
        }
    }
    kotlinx_class! {
        /// `Proc.Link`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Link {
            /// `min`.
            "min" => pub min: i32 = 2,
            /// `max`.
            "max" => pub max: i32 = 2,
            /// `each`.
            "each" => pub each: Filter = Filter::Any,
            /// `also`.
            "also" => pub also: Option<Filter> = None,
        }
    }
    kotlinx_class! {
        /// `Proc.Inherent`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Inherent {
            /// `from`.
            "from" => pub from: Where = Where::Hand,
            /// `condition`.
            "condition" => pub condition: Option<Cond> = None,
            /// `cost`.
            "cost" => pub cost: Vec<Step> = Vec::new(),
            /// `opt`.
            "opt" => pub opt: Option<Opt> = None,
            /// `pos`.
            "pos" => pub pos: Pos = Pos::Either,
        }
    }
}

/// `Proc`: a summoning procedure.
#[derive(Debug, Clone, PartialEq)]
pub enum Proc {
    /// `fusion`.
    Fusion(proc_::Fusion),
    /// `synchro`.
    Synchro(proc_::Synchro),
    /// `xyz`.
    Xyz(proc_::Xyz),
    /// `link`.
    Link(proc_::Link),
    /// `ritual`.
    Ritual,
    /// `inherent`.
    Inherent(proc_::Inherent),
    /// `?`.
    Unknown(Object),
}

impl Typed for Proc {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        lenient(
            element,
            config,
            |kind, rest, config| match kind {
                "fusion" => proc_::Fusion::read(rest, config).map(Self::Fusion),
                "synchro" => proc_::Synchro::read(rest, config).map(Self::Synchro),
                "xyz" => proc_::Xyz::read(rest, config).map(Self::Xyz),
                "link" => proc_::Link::read(rest, config).map(Self::Link),
                "ritual" => nothing(rest, config).map(|()| Self::Ritual),
                "inherent" => proc_::Inherent::read(rest, config).map(Self::Inherent),
                "?" => kept(rest, config).map(Self::Unknown),
                other => Err(Failure::new(format!("{other:?} is no procedure"))),
            },
            Self::Unknown,
        )
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let (kind, fields) = match self {
            Self::Fusion(p) => ("fusion", p.write(config)?),
            Self::Synchro(p) => ("synchro", p.write(config)?),
            Self::Xyz(p) => ("xyz", p.write(config)?),
            Self::Link(p) => ("link", p.write(config)?),
            Self::Ritual => ("ritual", no_fields()),
            Self::Inherent(p) => ("inherent", p.write(config)?),
            Self::Unknown(raw) => return Ok(as_it_came(raw)),
        };
        written(kind, fields, config)
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        crate::kotlinx_kinds!(
            maker,
            "fusion": proc_::Fusion,
            "synchro": proc_::Synchro,
            "xyz": proc_::Xyz,
            "link": proc_::Link,
            "ritual",
            "inherent": proc_::Inherent,
        )
    }
}

/// The payloads of [`Op`]'s subclasses.
pub mod op {
    use super::{
        Area, CardAttribute, Cond, DeclareKind, Dest, Filter, LevelRule, LinkRef, NegWhat, Num, Pick, Pos, Rel,
        Restriction, Spot, Step,
    };
    use crate::duel::state::UNTIL_TURN;
    use crate::duel::word::Word;
    use crate::kotlinx_class;

    /// `Op.FusionSummon`'s and `Op.RitualSummon`'s places: your hand and your Monster Zones.
    #[must_use]
    pub fn hand_and_monsters() -> Vec<Spot> {
        vec![Spot::new(Rel::You, Area::Hand), Spot::new(Rel::You, Area::Monsters)]
    }

    kotlinx_class! {
        /// `Op.Move`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Move {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `to`.
            "to" => pub to: Dest,
            /// `faceDown`.
            "faceDown" => pub face_down: bool = false,
        }
    }
    kotlinx_class! {
        /// A pick alone: `Op.Add`, `Send`, `Discard`, `Destroy`, `Tribute` and `Reveal`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Picked {
            /// `pick`.
            "pick" => pub pick: Pick,
        }
    }
    kotlinx_class! {
        /// `Op.Banish`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Banish {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `faceDown`.
            "faceDown" => pub face_down: bool = false,
        }
    }
    kotlinx_class! {
        /// `Op.Return`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Return {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `to`.
            "to" => pub to: Dest = Dest::Hand,
        }
    }
    kotlinx_class! {
        /// `Op.Draw`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Draw {
            /// `n`.
            "n" => pub n: i32 = 1,
            /// `rel`.
            "rel" => pub rel: Rel = Rel::You,
        }
    }
    kotlinx_class! {
        /// `Op.Shuffle`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Shuffle {
            /// `rel`.
            "rel" => pub rel: Rel = Rel::You,
            /// `pile`.
            "pile" => pub pile: Area = Area::Deck,
        }
    }
    kotlinx_class! {
        /// `Op.SpecialSummon`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct SpecialSummon {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `pos`.
            "pos" => pub pos: Pos = Pos::Either,
        }
    }
    kotlinx_class! {
        /// `Op.FusionSummon`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct FusionSummon {
            /// `fusion`.
            "fusion" => pub fusion: Filter,
            /// `materialsFrom`.
            "materialsFrom" => pub materials_from: Vec<Spot> = hand_and_monsters(),
        }
    }
    kotlinx_class! {
        /// `Op.RitualSummon`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct RitualSummon {
            /// `ritual`.
            "ritual" => pub ritual: Filter,
            /// `tributesFrom`.
            "tributesFrom" => pub tributes_from: Vec<Spot> = hand_and_monsters(),
            /// `levels`.
            "levels" => pub levels: LevelRule = LevelRule::AtLeast,
            /// `from`.
            "from" => pub from: Vec<Spot> = vec![Spot::new(Rel::You, Area::Hand)],
        }
    }
    kotlinx_class! {
        /// `Op.SynchroSummon`, `XyzSummon` and `LinkSummon`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct ByProc {
            /// `f`.
            "f" => pub f: Filter = Filter::Any,
        }
    }
    kotlinx_class! {
        /// `Op.Attach`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Attach {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `to`.
            "to" => pub to: String = Pick::SELF.to_string(),
        }
    }
    kotlinx_class! {
        /// `Op.Detach`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Detach {
            /// `n`.
            "n" => pub n: i32 = 1,
            /// `from`.
            "from" => pub from: String = Pick::SELF.to_string(),
        }
    }
    kotlinx_class! {
        /// `Op.Token`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Token {
            /// `name`.
            "name" => pub name: String,
            /// `attribute`.
            "attribute" => pub attribute: Option<CardAttribute> = None,
            /// `race`.
            "race" => pub race: Option<String> = None,
            /// `level`.
            "level" => pub level: Option<i32> = None,
            /// `atk`.
            "atk" => pub atk: i32 = 0,
            /// `def`.
            "def" => pub def: i32 = 0,
            /// `n`.
            "n" => pub n: i32 = 1,
            /// `pos`.
            "pos" => pub pos: Pos = Pos::Either,
            /// `rel`.
            "rel" => pub rel: Rel = Rel::You,
        }
    }
    kotlinx_class! {
        /// `Op.Negate`.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Negate {
            /// `what`.
            "what" => pub what: NegWhat = NegWhat::Activation,
            /// `link`.
            "link" => pub link: LinkRef = LinkRef::Answered,
            /// `bind`.
            "bind" => pub bind: Option<Word> = None,
        }
    }
    kotlinx_class! {
        /// `Op.NegateEffects`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct NegateEffects {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `until`.
            "until" => pub until: String = UNTIL_TURN.to_string(),
        }
    }
    kotlinx_class! {
        /// `Op.ChangeLevel`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct ChangeLevel {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `to`.
            "to" => pub to: Option<Num> = None,
            /// `by`.
            "by" => pub by: Option<Num> = None,
            /// `until`.
            "until" => pub until: String = UNTIL_TURN.to_string(),
        }
    }
    kotlinx_class! {
        /// `Op.Lp`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Lp {
            /// `rel`.
            "rel" => pub rel: Rel,
            /// `delta`.
            "delta" => pub delta: Num,
        }
    }
    kotlinx_class! {
        /// `Op.PayLp`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct PayLp {
            /// `n`.
            "n" => pub n: Num,
        }
    }
    kotlinx_class! {
        /// `Op.Counter`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Counter {
            /// `pick`.
            "pick" => pub pick: Pick,
            /// `kind`.
            "kind" => pub kind: String = String::new(),
            /// `delta`.
            "delta" => pub delta: i32 = 1,
        }
    }
    kotlinx_class! {
        /// `Op.NormalSummonAgain`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct NormalSummonAgain {
            /// `filter`.
            "filter" => pub filter: Filter = Filter::Any,
        }
    }
    kotlinx_class! {
        /// `Op.Choose`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Choose {
            /// `options`.
            "options" => pub options: Vec<Vec<Step>>,
            /// `who`.
            "who" => pub who: Rel = Rel::You,
            /// `labels`.
            "labels" => pub labels: Vec<String> = Vec::new(),
        }
    }
    kotlinx_class! {
        /// `Op.If`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct If {
            /// `cond`.
            "cond" => pub cond: Cond,
            /// `then`.
            "then" => pub then: Vec<Step> = Vec::new(),
            /// `otherwise`.
            "otherwise" => pub otherwise: Vec<Step> = Vec::new(),
        }
    }
    kotlinx_class! {
        /// `Op.Restrict`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Restrict {
            /// `restriction`.
            "restriction" => pub restriction: Restriction,
        }
    }
    kotlinx_class! {
        /// `Op.Declare`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Declare {
            /// `kind`.
            "kind" => pub kind: DeclareKind,
            /// `among`.
            "among" => pub among: Option<Filter> = None,
            /// `bind`.
            "bind" => pub bind: Word = Word::Known(super::Op::DECLARED),
        }
    }
}

/// `Op`: what a step does.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// `move`.
    Move(op::Move),
    /// `add`.
    Add(op::Picked),
    /// `send`.
    Send(op::Picked),
    /// `discard`.
    Discard(op::Picked),
    /// `destroy`.
    Destroy(op::Picked),
    /// `banish`.
    Banish(op::Banish),
    /// `tribute`.
    Tribute(op::Picked),
    /// `return`.
    Return(op::Return),
    /// `draw`.
    Draw(op::Draw),
    /// `shuffle`.
    Shuffle(op::Shuffle),
    /// `reveal`.
    Reveal(op::Picked),
    /// `special`.
    SpecialSummon(op::SpecialSummon),
    /// `fusion`.
    FusionSummon(op::FusionSummon),
    /// `ritual`.
    RitualSummon(op::RitualSummon),
    /// `synchro`.
    SynchroSummon(op::ByProc),
    /// `xyz`.
    XyzSummon(op::ByProc),
    /// `link`.
    LinkSummon(op::ByProc),
    /// `attach`.
    Attach(op::Attach),
    /// `detach`.
    Detach(op::Detach),
    /// `token`.
    Token(op::Token),
    /// `negate`.
    Negate(op::Negate),
    /// `negate-effects`.
    NegateEffects(op::NegateEffects),
    /// `level`.
    ChangeLevel(op::ChangeLevel),
    /// `lp`.
    Lp(op::Lp),
    /// `pay`.
    PayLp(op::PayLp),
    /// `counter`.
    Counter(op::Counter),
    /// `normal-again`.
    NormalSummonAgain(op::NormalSummonAgain),
    /// `choose`.
    Choose(op::Choose),
    /// `if`.
    If(op::If),
    /// `restrict`.
    Restrict(op::Restrict),
    /// `declare`.
    Declare(op::Declare),
    /// `?`: never used.
    Unknown(Object),
}

impl Op {
    /// `Declare.DECLARED`.
    pub const DECLARED: &'static str = "declared";
}

fn read_op(kind: &str, rest: &Element, config: &Config) -> Result<Op, Failure> {
    use op as o;
    Ok(match kind {
        "move" => Op::Move(o::Move::read(rest, config)?),
        "add" => Op::Add(o::Picked::read(rest, config)?),
        "send" => Op::Send(o::Picked::read(rest, config)?),
        "discard" => Op::Discard(o::Picked::read(rest, config)?),
        "destroy" => Op::Destroy(o::Picked::read(rest, config)?),
        "banish" => Op::Banish(o::Banish::read(rest, config)?),
        "tribute" => Op::Tribute(o::Picked::read(rest, config)?),
        "return" => Op::Return(o::Return::read(rest, config)?),
        "draw" => Op::Draw(o::Draw::read(rest, config)?),
        "shuffle" => Op::Shuffle(o::Shuffle::read(rest, config)?),
        "reveal" => Op::Reveal(o::Picked::read(rest, config)?),
        "special" => Op::SpecialSummon(o::SpecialSummon::read(rest, config)?),
        "fusion" => Op::FusionSummon(o::FusionSummon::read(rest, config)?),
        "ritual" => Op::RitualSummon(o::RitualSummon::read(rest, config)?),
        "synchro" => Op::SynchroSummon(o::ByProc::read(rest, config)?),
        "xyz" => Op::XyzSummon(o::ByProc::read(rest, config)?),
        "link" => Op::LinkSummon(o::ByProc::read(rest, config)?),
        "attach" => Op::Attach(o::Attach::read(rest, config)?),
        "detach" => Op::Detach(o::Detach::read(rest, config)?),
        "token" => Op::Token(o::Token::read(rest, config)?),
        "negate" => Op::Negate(o::Negate::read(rest, config)?),
        "negate-effects" => Op::NegateEffects(o::NegateEffects::read(rest, config)?),
        "level" => Op::ChangeLevel(o::ChangeLevel::read(rest, config)?),
        "lp" => Op::Lp(o::Lp::read(rest, config)?),
        "pay" => Op::PayLp(o::PayLp::read(rest, config)?),
        "counter" => Op::Counter(o::Counter::read(rest, config)?),
        "normal-again" => Op::NormalSummonAgain(o::NormalSummonAgain::read(rest, config)?),
        "choose" => Op::Choose(o::Choose::read(rest, config)?),
        "if" => Op::If(o::If::read(rest, config)?),
        "restrict" => Op::Restrict(o::Restrict::read(rest, config)?),
        "declare" => Op::Declare(o::Declare::read(rest, config)?),
        "?" => Op::Unknown(kept(rest, config)?),
        other => return Err(Failure::new(format!("{other:?} is no step"))),
    })
}

impl Typed for Op {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        lenient(element, config, read_op, Self::Unknown)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let (kind, fields) = match self {
            Self::Move(o) => ("move", o.write(config)?),
            Self::Add(o) => ("add", o.write(config)?),
            Self::Send(o) => ("send", o.write(config)?),
            Self::Discard(o) => ("discard", o.write(config)?),
            Self::Destroy(o) => ("destroy", o.write(config)?),
            Self::Banish(o) => ("banish", o.write(config)?),
            Self::Tribute(o) => ("tribute", o.write(config)?),
            Self::Return(o) => ("return", o.write(config)?),
            Self::Draw(o) => ("draw", o.write(config)?),
            Self::Shuffle(o) => ("shuffle", o.write(config)?),
            Self::Reveal(o) => ("reveal", o.write(config)?),
            Self::SpecialSummon(o) => ("special", o.write(config)?),
            Self::FusionSummon(o) => ("fusion", o.write(config)?),
            Self::RitualSummon(o) => ("ritual", o.write(config)?),
            Self::SynchroSummon(o) => ("synchro", o.write(config)?),
            Self::XyzSummon(o) => ("xyz", o.write(config)?),
            Self::LinkSummon(o) => ("link", o.write(config)?),
            Self::Attach(o) => ("attach", o.write(config)?),
            Self::Detach(o) => ("detach", o.write(config)?),
            Self::Token(o) => ("token", o.write(config)?),
            Self::Negate(o) => ("negate", o.write(config)?),
            Self::NegateEffects(o) => ("negate-effects", o.write(config)?),
            Self::ChangeLevel(o) => ("level", o.write(config)?),
            Self::Lp(o) => ("lp", o.write(config)?),
            Self::PayLp(o) => ("pay", o.write(config)?),
            Self::Counter(o) => ("counter", o.write(config)?),
            Self::NormalSummonAgain(o) => ("normal-again", o.write(config)?),
            Self::Choose(o) => ("choose", o.write(config)?),
            Self::If(o) => ("if", o.write(config)?),
            Self::Restrict(o) => ("restrict", o.write(config)?),
            Self::Declare(o) => ("declare", o.write(config)?),
            Self::Unknown(raw) => return Ok(as_it_came(raw)),
        };
        written(kind, fields, config)
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        use op as o;
        crate::kotlinx_kinds!(
            maker,
            "move": o::Move,
            "add": o::Picked,
            "send": o::Picked,
            "discard": o::Picked,
            "destroy": o::Picked,
            "banish": o::Banish,
            "tribute": o::Picked,
            "return": o::Return,
            "draw": o::Draw,
            "shuffle": o::Shuffle,
            "reveal": o::Picked,
            "special": o::SpecialSummon,
            "fusion": o::FusionSummon,
            "ritual": o::RitualSummon,
            "synchro": o::ByProc,
            "xyz": o::ByProc,
            "link": o::ByProc,
            "attach": o::Attach,
            "detach": o::Detach,
            "token": o::Token,
            "negate": o::Negate,
            "negate-effects": o::NegateEffects,
            "level": o::ChangeLevel,
            "lp": o::Lp,
            "pay": o::PayLp,
            "counter": o::Counter,
            "normal-again": o::NormalSummonAgain,
            "choose": o::Choose,
            "if": o::If,
            "restrict": o::Restrict,
            "declare": o::Declare,
        )
    }
}

// ---- the tag and its memo ---------------------------------------------------------------------------------------

kotlinx_class! {
    /// `FxTag`: which written effect or procedure made a log entry.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxTag {
        /// `uid`: the card whose effect or procedure it is; 0 for a move of the turn's own.
        "uid" => pub uid: i32,
        /// `effect`: "e1"…, `proc` or `rule`.
        "effect" => pub effect: Word,
        /// `part`: cost, activate, resolve, proc, rule or skip.
        "part" => pub part: Word,
        /// `link`: its chain link, 1-based.
        "link" => pub link: Option<i32> = None,
        /// `script`: the first 12 hex digits of the compiled script's hash.
        "script" => pub script: Word = Word::default(),
        /// `verified`.
        "verified" => pub verified: bool = false,
        /// `memo`: what the engine knew that the action does not say.
        "memo" => pub memo: Option<Arc<FxMemo>> = None,
    }
}

impl FxTag {
    /// `PROC`.
    pub const PROC: &'static str = "proc";
    /// `RULE`.
    pub const RULE: &'static str = "rule";
    /// `COST`.
    pub const COST: &'static str = "cost";
    /// `ACTIVATE`.
    pub const ACTIVATE: &'static str = "activate";
    /// `RESOLVE`.
    pub const RESOLVE: &'static str = "resolve";
    /// `SKIP`: a waiting trigger let go.
    pub const SKIP: &'static str = "skip";

    /// A tag with nothing past its card, effect and part.
    #[must_use]
    pub fn of(uid: i32, effect: impl Into<Word>, part: &'static str) -> Self {
        Self {
            uid,
            effect: effect.into(),
            part: Word::Known(part),
            link: None,
            script: Word::default(),
            verified: false,
            memo: None,
        }
    }
}

kotlinx_class! {
    /// `FxMemo`.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct FxMemo {
        /// `batch`.
        "batch" => pub batch: Option<i32> = None,
        /// `bound`.
        "bound" => pub bound: Map<Word, Vec<i32>> = Map::default(),
        /// `declared`.
        "declared" => pub declared: Map<Word, Declared> = Map::default(),
        /// `level`.
        "level" => pub level: Option<LevelChange> = None,
        /// `grant`.
        "grant" => pub grant: Option<Filter> = None,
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

impl FxMemo {
    /// A memo of its batch alone.
    #[must_use]
    pub fn batch(batch: i32) -> Self {
        Self { batch: Some(batch), ..Self::default() }
    }
}

kotlinx_class! {
    /// `Declared`: a declaration's answer.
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
    /// `LevelChange`: a Level set or moved by an effect while the card stays the instance `life`.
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

kotlinx_class! {
    /// `Negation`: a card's effects negated while it stays the instance `life`.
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
