//! `core/duel/DuelAction.kt`: [`Place`], where a card goes, and [`DuelAction`], everything a player, Ai or the
//! network can do to the table, as data. The log is a list of these; a replay is that list played.
//!
//! Both are sealed classes written with their kind under `"t"` (`DuelCodec`). A field typed with one subclass alone
//! (a token's zone, a pick's piles) is written without it. An action this build does not know reads as
//! [`DuelAction::Unknown`] in the log (`LenientAction`, in [`super::log`]); read alone, as the engine's trace reads
//! them, it fails.
//!
//! Parity lanes: `duel-codec`, `duel-rules`.

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::json::{Element, Object};
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;

use super::dice::throw::DiceThrow;
use super::dice::toss::Toss;
use super::state::{PileKind, ZoneKind};
use super::word::Word;

kotlinx_class! {
    /// `Place.Zone`: a single zone. For the Extra Monster Zones the seat is the monster's controller, the zone shared.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Zone {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `kind`.
        "kind" => pub kind: ZoneKind,
        /// `index`.
        "index" => pub index: i32 = 0,
    }
}

kotlinx_class! {
    /// `Place.Pile`: a pile. `at` none is its natural place (the deck's top, the hand's right end); 0 the top, -1 the
    /// bottom, n before index n.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Pile {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `kind`.
        "kind" => pub kind: PileKind,
        /// `at`.
        "at" => pub at: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `Place.Under`: beneath a card on the field, as a material; `index` -1 is the bottom.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Under {
        /// `host`.
        "host" => pub host: i32,
        /// `index`.
        "index" => pub index: i32 = -1,
    }
}

/// `Place`: where a card goes, or stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// `zone`.
    Zone(Zone),
    /// `pile`.
    Pile(Pile),
    /// `under`.
    Under(Under),
    /// `void`: out of the duel, where a token goes when it leaves the field.
    Void,
}

impl Place {
    /// `Place.TOP`: a pile's top.
    pub const TOP: i32 = 0;
    /// `Place.BOTTOM`: a pile's bottom.
    pub const BOTTOM: i32 = -1;

    /// A zone.
    #[must_use]
    pub const fn zone(seat: i32, kind: ZoneKind, index: i32) -> Self {
        Self::Zone(Zone { seat, kind, index })
    }

    /// A place in a pile.
    #[must_use]
    pub const fn pile(seat: i32, kind: PileKind, at: Option<i32>) -> Self {
        Self::Pile(Pile { seat, kind, at })
    }

    /// Whether it is a place in `kind` of pile.
    pub(crate) fn is_pile(&self, kind: PileKind) -> bool {
        matches!(self, Self::Pile(p) if p.kind == kind)
    }
}

/// A data object: nothing to read but keys it does not have.
fn read_object(rest: &Element, config: &Config) -> Result<(), Failure> {
    for key in kotlinx::object(rest)?.keys() {
        kotlinx::unknown(key, config)?;
    }
    Ok(())
}

fn empty() -> Element {
    Element::Object(Object::default())
}

impl Typed for Place {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let (kind, rest, config) = &kotlinx::discriminated(element, config)?;
        match kind.as_str() {
            "zone" => Zone::read(rest, config).map(Self::Zone),
            "pile" => Pile::read(rest, config).map(Self::Pile),
            "under" => Under::read(rest, config).map(Self::Under),
            "void" => read_object(rest, config).map(|()| Self::Void),
            other => Err(Failure::new(format!("{other:?} is no place"))),
        }
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        match self {
            Self::Zone(z) => kotlinx::with_discriminator("zone", z.write(config)?, config),
            Self::Pile(p) => kotlinx::with_discriminator("pile", p.write(config)?, config),
            Self::Under(u) => kotlinx::with_discriminator("under", u.write(config)?, config),
            Self::Void => kotlinx::with_discriminator("void", empty(), config),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        crate::kotlinx_kinds!(
            maker,
            "zone": Zone,
            "pile": Pile,
            "under": Under,
            "void",
        )
    }
}

kotlinx_class! {
    /// `DuelAction.Move`: a card moved; `over` lays it on top of the monster in the zone, that monster and its
    /// materials beneath it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Move {
        /// `uid`.
        "uid" => pub uid: i32,
        /// `to`.
        "to" => pub to: Place,
        /// `pos`.
        "pos" => pub pos: Option<CardPosition> = None,
        /// `how`.
        "how" => pub how: Option<Word> = None,
        /// `over`.
        "over" => pub over: bool = false,
    }
}

kotlinx_class! {
    /// `DuelAction.Draw`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Draw {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `n`.
        "n" => pub n: i32 = 1,
    }
}

kotlinx_class! {
    /// `DuelAction.Shuffle`: a pile shuffled by its stamped `salt`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Shuffle {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `pile`.
        "pile" => pub pile: PileKind = PileKind::Deck,
        /// `salt`.
        "salt" => pub salt: i64 = 0,
    }
}

kotlinx_class! {
    /// `DuelAction.Position`, written `pos`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Position {
        /// `uid`.
        "uid" => pub uid: i32,
        /// `pos`.
        "pos" => pub pos: CardPosition,
    }
}

kotlinx_class! {
    /// `DuelAction.Counter`: `delta` counters of `kind` (blank: "a counter").
    #[derive(Debug, Clone, PartialEq)]
    pub struct Counter {
        /// `uid`.
        "uid" => pub uid: i32,
        /// `delta`.
        "delta" => pub delta: i32,
        /// `kind`.
        "kind" => pub kind: String = String::new(),
    }
}

kotlinx_class! {
    /// `DuelAction.Token`: a token on the field; its uid stamped on commit, the table's next before 1.0.86.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Token {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `to`.
        "to" => pub to: Zone,
        /// `pos`.
        "pos" => pub pos: CardPosition = CardPosition::FaceUpDef,
        /// `code`.
        "code" => pub code: i32 = 0,
        /// `name`.
        "name" => pub name: String = "Token".to_string(),
        /// `atk`.
        "atk" => pub atk: Option<i32> = None,
        /// `def`.
        "def" => pub def: Option<i32> = None,
        /// `uid`.
        "uid" => pub uid: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Lp`: life points changed by `delta`, or set to `set`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Lp {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `delta`.
        "delta" => pub delta: i32 = 0,
        /// `set`.
        "set" => pub set: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Phase`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Phase {
        /// `phase`.
        "phase" => pub phase: DuelPhase,
    }
}

kotlinx_class! {
    /// `DuelAction.Propose`: the seat whose turn it is not asks to move on.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Propose {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `phase`.
        "phase" => pub phase: Option<DuelPhase> = None,
        /// `end`.
        "end" => pub end: bool = false,
    }
}

kotlinx_class! {
    /// `DuelAction.Decline`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Decline {
        /// `seat`.
        "seat" => pub seat: i32,
    }
}

kotlinx_class! {
    /// `DuelAction.Lock`: a lock written down; its id stamped on commit.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Lock {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `text`.
        "text" => pub text: String,
        /// `until`.
        "until" => pub until: String = super::state::UNTIL_TURN.to_string(),
        /// `id`.
        "id" => pub id: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Unlock`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Unlock {
        /// `id`.
        "id" => pub id: i32,
    }
}

kotlinx_class! {
    /// `DuelAction.ChainAdd`, written `chain`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChainAdd {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `uid`.
        "uid" => pub uid: Option<i32> = None,
        /// `note`.
        "note" => pub note: Word = Word::default(),
        /// `targets`.
        "targets" => pub targets: Vec<i32> = Vec::new(),
    }
}

kotlinx_class! {
    /// `DuelAction.Attack`: an attack declared; directly when there is no target.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Attack {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `attacker`.
        "attacker" => pub attacker: i32,
        /// `target`.
        "target" => pub target: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Negate`: Chain Link `link` (1-based) negated.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Negate {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `link`.
        "link" => pub link: i32,
    }
}

kotlinx_class! {
    /// `DuelAction.Keep`: a resolved link's card stays on the field.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Keep {
        /// `uid`.
        "uid" => pub uid: i32,
    }
}

kotlinx_class! {
    /// `DuelAction.Target`: arrows drawn, or with `on` false cleared.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Target {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `from`.
        "from" => pub from: Option<i32> = None,
        /// `to`.
        "to" => pub to: Vec<i32> = Vec::new(),
        /// `on`.
        "on" => pub on: bool = true,
    }
}

kotlinx_class! {
    /// `DuelAction.Reveal`: cards shown to `to` (none: both seats).
    #[derive(Debug, Clone, PartialEq)]
    pub struct Reveal {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `uids`.
        "uids" => pub uids: Vec<i32>,
        /// `to`.
        "to" => pub to: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Coin`: a coin flipped, its face and throw stamped on commit.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Coin {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `heads`.
        "heads" => pub heads: bool = true,
        /// `toss`.
        "toss" => pub toss: Option<Toss> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Dice`: a die rolled, its value and throw stamped on commit.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Dice {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `value`.
        "value" => pub value: i32 = 1,
        /// `toss`.
        "toss" => pub toss: Option<Toss> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Stow`: the seat's die, coin or both (none) put back beside its Extra Deck.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Stow {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `coin`.
        "coin" => pub coin: Option<bool> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Pick`: `n` cards picked at random by the stamped `salt` and moved to `to`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Pick {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `to`.
        "to" => pub to: Pile,
        /// `from`.
        "from" => pub from: Option<Pile> = None,
        /// `among`.
        "among" => pub among: Vec<i32> = Vec::new(),
        /// `n`.
        "n" => pub n: i32 = 1,
        /// `pos`.
        "pos" => pub pos: Option<CardPosition> = None,
        /// `how`.
        "how" => pub how: Option<Word> = None,
        /// `salt`.
        "salt" => pub salt: i64 = 0,
    }
}

kotlinx_class! {
    /// `DuelAction.OpeningRoll`: a seat's two dice for who goes first, stamped on commit.
    #[derive(Debug, Clone, PartialEq)]
    pub struct OpeningRoll {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `values`.
        "values" => pub values: Vec<i32> = Vec::new(),
        /// `toss`.
        "toss" => pub toss: Option<DiceThrow> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.GoFirst`: the roll's winner goes first, or second when `first` is false.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GoFirst {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `first`.
        "first" => pub first: bool = true,
    }
}

kotlinx_class! {
    /// `DuelAction.Chat`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Chat {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `text`.
        "text" => pub text: String,
    }
}

kotlinx_class! {
    /// `DuelAction.Ping`: a nudge on a card or a place.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Ping {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `kind`.
        "kind" => pub kind: String = PING_LOOK.to_string(),
        /// `uid`.
        "uid" => pub uid: Option<i32> = None,
        /// `place`.
        "place" => pub place: Option<Place> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Thinking`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Thinking {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `on`.
        "on" => pub on: bool = true,
    }
}

kotlinx_class! {
    /// `DuelAction.Answer`: the responder answers a response window.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Answer {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `respond`.
        "respond" => pub respond: bool,
    }
}

kotlinx_class! {
    /// `DuelAction.Note`: a line in the log.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Note {
        /// `text`.
        "text" => pub text: String,
        /// `seat`.
        "seat" => pub seat: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `DuelAction.Concede`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Concede {
        /// `seat`.
        "seat" => pub seat: i32,
    }
}

kotlinx_class! {
    /// `DuelAction.Unknown`, written `?`: an action from a newer build, kept as it was written.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Unknown {
        /// `raw`.
        "raw" => pub raw: Object = Object::default(),
    }
}

/// `PING_LOOK`: "look at this".
pub const PING_LOOK: &str = "look";
/// `PING_OK`.
pub const PING_OK: &str = "ok";
/// `PING_NO`.
pub const PING_NO: &str = "no";
/// `PING_WAIT`.
pub const PING_WAIT: &str = "wait";

/// `DuelAction`: everything that can be done to the table.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum DuelAction {
    Move(Move),
    Draw(Draw),
    Shuffle(Shuffle),
    Position(Position),
    Counter(Counter),
    Token(Token),
    Lp(Lp),
    Phase(Phase),
    EndTurn,
    Propose(Propose),
    Decline(Decline),
    Lock(Lock),
    Unlock(Unlock),
    ChainAdd(ChainAdd),
    ChainResolve,
    ChainClear,
    Attack(Attack),
    Negate(Negate),
    Keep(Keep),
    Target(Target),
    Reveal(Reveal),
    /// Boxed with [`DuelAction::Dice`]: a throw's numbers would make every action, a move's too, as large as they are.
    Coin(Box<Coin>),
    Dice(Box<Dice>),
    Stow(Stow),
    Pick(Pick),
    OpeningRoll(OpeningRoll),
    GoFirst(GoFirst),
    Chat(Chat),
    Ping(Ping),
    Thinking(Thinking),
    Answer(Answer),
    Note(Note),
    Concede(Concede),
    Unknown(Unknown),
}

impl DuelAction {
    /// `it::class.simpleName`: its kind, as a window and a match's end say it.
    #[must_use]
    pub(crate) fn kotlin_name(&self) -> String {
        let said = format!("{self:?}");
        said.split('(').next().unwrap_or_default().to_string()
    }

    /// `social`: talk that never changes the table, never ends a thinking mark or waits on a window.
    #[must_use]
    pub fn social(&self) -> bool {
        matches!(
            self,
            Self::Chat(_)
                | Self::Ping(_)
                | Self::Thinking(_)
                | Self::Note(_)
                | Self::Unknown(_)
                | Self::Propose(_)
                | Self::Decline(_)
                | Self::Lock(_)
                | Self::Unlock(_)
                | Self::Stow(_)
        )
    }
}

/// The plain serializer's reading of a kind and the rest of its object.
fn read_kind(kind: &str, rest: &Element, config: &Config) -> Result<DuelAction, Failure> {
    Ok(match kind {
        "move" => DuelAction::Move(Move::read(rest, config)?),
        "draw" => DuelAction::Draw(Draw::read(rest, config)?),
        "shuffle" => DuelAction::Shuffle(Shuffle::read(rest, config)?),
        "pos" => DuelAction::Position(Position::read(rest, config)?),
        "counter" => DuelAction::Counter(Counter::read(rest, config)?),
        "token" => DuelAction::Token(Token::read(rest, config)?),
        "lp" => DuelAction::Lp(Lp::read(rest, config)?),
        "phase" => DuelAction::Phase(Phase::read(rest, config)?),
        "end" => read_object(rest, config).map(|()| DuelAction::EndTurn)?,
        "propose" => DuelAction::Propose(Propose::read(rest, config)?),
        "decline" => DuelAction::Decline(Decline::read(rest, config)?),
        "lock" => DuelAction::Lock(Lock::read(rest, config)?),
        "unlock" => DuelAction::Unlock(Unlock::read(rest, config)?),
        "chain" => DuelAction::ChainAdd(ChainAdd::read(rest, config)?),
        "resolve" => read_object(rest, config).map(|()| DuelAction::ChainResolve)?,
        "clear" => read_object(rest, config).map(|()| DuelAction::ChainClear)?,
        "attack" => DuelAction::Attack(Attack::read(rest, config)?),
        "negate" => DuelAction::Negate(Negate::read(rest, config)?),
        "keep" => DuelAction::Keep(Keep::read(rest, config)?),
        "target" => DuelAction::Target(Target::read(rest, config)?),
        "reveal" => DuelAction::Reveal(Reveal::read(rest, config)?),
        "coin" => DuelAction::Coin(Box::new(Coin::read(rest, config)?)),
        "dice" => DuelAction::Dice(Box::new(Dice::read(rest, config)?)),
        "stow" => DuelAction::Stow(Stow::read(rest, config)?),
        "pick" => DuelAction::Pick(Pick::read(rest, config)?),
        "opening-roll" => DuelAction::OpeningRoll(OpeningRoll::read(rest, config)?),
        "go-first" => DuelAction::GoFirst(GoFirst::read(rest, config)?),
        "chat" => DuelAction::Chat(Chat::read(rest, config)?),
        "ping" => DuelAction::Ping(Ping::read(rest, config)?),
        "thinking" => DuelAction::Thinking(Thinking::read(rest, config)?),
        "answer" => DuelAction::Answer(Answer::read(rest, config)?),
        "note" => DuelAction::Note(Note::read(rest, config)?),
        "concede" => DuelAction::Concede(Concede::read(rest, config)?),
        "?" => DuelAction::Unknown(Unknown::read(rest, config)?),
        other => return Err(Failure::new(format!("{other:?} is no action"))),
    })
}

/// `DuelAction.serializer()`: the action read alone, an action this build does not know a failure.
impl Typed for DuelAction {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let (kind, rest, config) = &kotlinx::discriminated(element, config)?;
        read_kind(kind, rest, config)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let (kind, fields) = match self {
            Self::Move(a) => ("move", a.write(config)?),
            Self::Draw(a) => ("draw", a.write(config)?),
            Self::Shuffle(a) => ("shuffle", a.write(config)?),
            Self::Position(a) => ("pos", a.write(config)?),
            Self::Counter(a) => ("counter", a.write(config)?),
            Self::Token(a) => ("token", a.write(config)?),
            Self::Lp(a) => ("lp", a.write(config)?),
            Self::Phase(a) => ("phase", a.write(config)?),
            Self::EndTurn => ("end", empty()),
            Self::Propose(a) => ("propose", a.write(config)?),
            Self::Decline(a) => ("decline", a.write(config)?),
            Self::Lock(a) => ("lock", a.write(config)?),
            Self::Unlock(a) => ("unlock", a.write(config)?),
            Self::ChainAdd(a) => ("chain", a.write(config)?),
            Self::ChainResolve => ("resolve", empty()),
            Self::ChainClear => ("clear", empty()),
            Self::Attack(a) => ("attack", a.write(config)?),
            Self::Negate(a) => ("negate", a.write(config)?),
            Self::Keep(a) => ("keep", a.write(config)?),
            Self::Target(a) => ("target", a.write(config)?),
            Self::Reveal(a) => ("reveal", a.write(config)?),
            Self::Coin(a) => ("coin", a.write(config)?),
            Self::Dice(a) => ("dice", a.write(config)?),
            Self::Stow(a) => ("stow", a.write(config)?),
            Self::Pick(a) => ("pick", a.write(config)?),
            Self::OpeningRoll(a) => ("opening-roll", a.write(config)?),
            Self::GoFirst(a) => ("go-first", a.write(config)?),
            Self::Chat(a) => ("chat", a.write(config)?),
            Self::Ping(a) => ("ping", a.write(config)?),
            Self::Thinking(a) => ("thinking", a.write(config)?),
            Self::Answer(a) => ("answer", a.write(config)?),
            Self::Note(a) => ("note", a.write(config)?),
            Self::Concede(a) => ("concede", a.write(config)?),
            Self::Unknown(a) => ("?", a.write(config)?),
        };
        kotlinx::with_discriminator(kind, fields, config)
    }

    /// A data class's equality. A throw's numbers compare as doubles do here, where Kotlin's `Double.compare` tells
    /// -0.0 from 0.0; nothing in the slice compares two actions holding throws.
    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        crate::kotlinx_kinds!(
            maker,
            "move": Move,
            "draw": Draw,
            "shuffle": Shuffle,
            "pos": Position,
            "counter": Counter,
            "token": Token,
            "lp": Lp,
            "phase": Phase,
            "end",
            "propose": Propose,
            "decline": Decline,
            "lock": Lock,
            "unlock": Unlock,
            "chain": ChainAdd,
            "resolve",
            "clear",
            "attack": Attack,
            "negate": Negate,
            "keep": Keep,
            "target": Target,
            "reveal": Reveal,
            "coin": Coin,
            "dice": Dice,
            "stow": Stow,
            "pick": Pick,
            "opening-roll": OpeningRoll,
            "go-first": GoFirst,
            "chat": Chat,
            "ping": Ping,
            "thinking": Thinking,
            "answer": Answer,
            "note": Note,
            "concede": Concede,
        )
    }
}
