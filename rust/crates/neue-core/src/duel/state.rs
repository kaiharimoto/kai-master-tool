//! `core/duel/DuelState.kt`: the duel simulator's table. Two seats, each with its zones and piles, the Extra Monster
//! Zones they share, and what goes on between them: whose turn, the phase, the chain written down by hand, arrows,
//! who is thinking. Manual, as `DuelingBook` is: nothing here knows what a card's text allows.
//!
//! Every card keeps a uid for the whole duel, and the lists hold uids: a pile's index 0 is its top, a hand's its
//! leftmost card.
//!
//! [`DuelState::place_of`] answers where a card stands as Kotlin's does, and by the same road, because the road shows
//! on a table that holds a uid in two places (only a file can make one): the first two asks of a table walk it; after
//! that a table made by the rules builds a place index from the nearest one built before it, walking only what changed
//! (`madeFrom`, `carried`), and any other table walks itself whole once.
//!
//! Parity lanes: `duel-rules`, `duel-codec`, `duel-view`.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::json::Element;
use crate::kotlinx::{Config, Failure, Map, Set, Typed};
use crate::{kotlinx_class, kotlinx_enum};

use super::Thrown;
use super::action::{Place, Zone};
use super::card_map::Cards;
use super::dice::toss::Toss;
use super::effects::goldfish::table_key::Hashed;
use super::opening::Opening;
use super::word::Word;

/// `ZONES`: Monster and Spell & Trap Zones a seat has.
pub const ZONES: usize = 5;
/// `START_LP`.
pub const START_LP: i32 = 8000;
/// `SEAT_UIDS`: seat 0's cards are 1.., seat 1's 1001...
pub const SEAT_UIDS: i32 = 1000;
/// `TOKEN_UIDS`: tokens from here on.
pub const TOKEN_UIDS: i32 = 100_000;

/// `Lock.UNTIL_TURN`.
pub const UNTIL_TURN: &str = "turn";
/// `Lock.UNTIL_CHAIN`.
pub const UNTIL_CHAIN: &str = "chain";
/// `Lock.UNTIL_DUEL`.
pub const UNTIL_DUEL: &str = "duel";

/// Asks of [`DuelState::place_of`] answered by walking the table before it is indexed.
const SCANS: u8 = 2;

kotlinx_enum! {
    /// `ZoneKind`.
    pub enum ZoneKind {
        /// A Main Monster Zone.
        Monster = "MONSTER",
        /// A Spell & Trap Zone (0 and 4 are the Pendulum Zones).
        Spell = "SPELL",
        /// The Field Zone.
        Field = "FIELD",
        /// An Extra Monster Zone, shared.
        Emz = "EMZ",
    }
}

kotlinx_enum! {
    /// `PileKind`.
    pub enum PileKind {
        /// The hand.
        Hand = "HAND",
        /// The Main Deck.
        Deck = "DECK",
        /// The Extra Deck.
        Extra = "EXTRA",
        /// The graveyard.
        Gy = "GY",
        /// The banished pile.
        Banished = "BANISHED",
    }
}

impl PileKind {
    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Hand => "Hand",
            Self::Deck => "Deck",
            Self::Extra => "Extra Deck",
            Self::Gy => "GY",
            Self::Banished => "Banished",
        }
    }
}

kotlinx_class! {
    /// `CardInst`: one physical card or token. `code` is its passcode, 0 for a token without one.
    #[derive(Debug, Clone)]
    pub struct CardInst {
        /// `uid`.
        "uid" => pub uid: i32,
        /// `code`.
        "code" => pub code: i32,
        /// `owner`.
        "owner" => pub owner: i32,
        /// `controller`.
        "controller" => pub controller: i32 = *std::borrow::Borrow::<i32>::borrow(&owner),
        /// `pos`.
        "pos" => pub pos: CardPosition = CardPosition::FaceDownDef,
        /// `counters`.
        "counters" => pub counters: Map<String, i32> = Map::default(),
        /// `token`.
        "token" => pub token: bool = false,
        /// `name`.
        "name" => pub name: Option<String> = None,
        /// `under`.
        "under" => pub under: Vec<i32> = Vec::new(),
        /// `atk`.
        "atk" => pub atk: Option<i32> = None,
        /// `def`.
        "def" => pub def: Option<i32> = None,
        /// `extraDeck`.
        "extraDeck" => pub extra_deck: bool = false,
    }
}

impl CardInst {
    /// A card of `owner`, controlled by them, face-down in Defense Position, with nothing on it.
    #[must_use]
    pub fn new(uid: i32, code: i32, owner: i32) -> Self {
        Self {
            uid,
            code,
            owner,
            controller: owner,
            pos: CardPosition::FaceDownDef,
            counters: Map::default(),
            token: false,
            name: None,
            under: Vec::new(),
            atk: None,
            def: None,
            extra_deck: false,
        }
    }

    /// `faceUp`.
    #[must_use]
    pub fn face_up(&self) -> bool {
        self.pos.face_up()
    }

    /// `defense`: in a Defense Position.
    #[must_use]
    pub fn defense(&self) -> bool {
        matches!(self.pos, CardPosition::FaceUpDef | CardPosition::FaceDownDef)
    }
}

kotlinx_class! {
    /// `SeatState`: one seat's life points, piles and zones.
    #[derive(Debug, Clone)]
    pub struct SeatState {
        /// `name`.
        "name" => pub name: String = String::new(),
        /// `lp`.
        "lp" => pub lp: i32 = START_LP,
        /// `hand`.
        "hand" => pub hand: Rc<Vec<i32>> = Rc::default(),
        /// `deck`.
        "deck" => pub deck: Rc<Vec<i32>> = Rc::default(),
        /// `extra`.
        "extra" => pub extra: Rc<Vec<i32>> = Rc::default(),
        /// `gy`.
        "gy" => pub gy: Rc<Vec<i32>> = Rc::default(),
        /// `banished`.
        "banished" => pub banished: Rc<Vec<i32>> = Rc::default(),
        /// `monsters`.
        "monsters" => pub monsters: Rc<Vec<Option<i32>>> = Rc::new(vec![None; ZONES]),
        /// `spells`.
        "spells" => pub spells: Rc<Vec<Option<i32>>> = Rc::new(vec![None; ZONES]),
        /// `field`.
        "field" => pub field: Option<i32> = None,
    }
}

impl Default for SeatState {
    fn default() -> Self {
        Self {
            name: String::new(),
            lp: START_LP,
            hand: Rc::default(),
            deck: Rc::default(),
            extra: Rc::default(),
            gy: Rc::default(),
            banished: Rc::default(),
            monsters: Rc::new(vec![None; ZONES]),
            spells: Rc::new(vec![None; ZONES]),
            field: None,
        }
    }
}

impl SeatState {
    /// `pile(kind)`.
    #[must_use]
    pub fn pile(&self, kind: PileKind) -> &Rc<Vec<i32>> {
        match kind {
            PileKind::Hand => &self.hand,
            PileKind::Deck => &self.deck,
            PileKind::Extra => &self.extra,
            PileKind::Gy => &self.gy,
            PileKind::Banished => &self.banished,
        }
    }

    /// `withPile(kind, …)`: that pile, to change.
    pub(crate) fn pile_mut(&mut self, kind: PileKind) -> &mut Rc<Vec<i32>> {
        match kind {
            PileKind::Hand => &mut self.hand,
            PileKind::Deck => &mut self.deck,
            PileKind::Extra => &mut self.extra,
            PileKind::Gy => &mut self.gy,
            PileKind::Banished => &mut self.banished,
        }
    }
}

kotlinx_class! {
    /// `ChainLink`: Chain Link 1 first in the chain.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChainLink {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `uid`.
        "uid" => pub uid: Option<i32> = None,
        /// `note`.
        "note" => pub note: Word = Word::default(),
        /// `targets`.
        "targets" => pub targets: Vec<i32> = Vec::new(),
        /// `negated`.
        "negated" => pub negated: bool = false,
    }
}

kotlinx_class! {
    /// `Attack`: `attacker` attacks `target`, or directly when there is none.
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
    /// `Proposal`: `seat` asks to go to `phase`, or to end the turn when `end`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Proposal {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `phase`.
        "phase" => pub phase: Option<DuelPhase> = None,
        /// `end`.
        "end" => pub end: bool = false,
    }
}

kotlinx_class! {
    /// `Lock`: a lock written down, lasting `until` the end of the turn, the chain or the duel. The table never
    /// enforces it; it reminds.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Lock {
        /// `id`.
        "id" => pub id: i32,
        /// `seat`.
        "seat" => pub seat: i32,
        /// `text`.
        "text" => pub text: String,
        /// `until`.
        "until" => pub until: String = UNTIL_TURN.to_string(),
    }
}

kotlinx_class! {
    /// `Arrow`: a line one seat draws from a card, or from itself, to others.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Arrow {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `from`.
        "from" => pub from: Option<i32> = None,
        /// `to`.
        "to" => pub to: Vec<i32> = Vec::new(),
    }
}

kotlinx_class! {
    /// `ResponseWindow`: `opener` did something `responder` may answer; `entry` is the log entry that opened it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ResponseWindow {
        /// `opener`.
        "opener" => pub opener: i32,
        /// `responder`.
        "responder" => pub responder: i32,
        /// `entry`.
        "entry" => pub entry: i32,
        /// `what`.
        "what" => pub what: String = String::new(),
    }
}

kotlinx_class! {
    /// `Chance`: a die or a coin lying where it landed; `value` the die's number, the coin's 1 for heads.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Chance {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `coin`.
        "coin" => pub coin: bool,
        /// `value`.
        "value" => pub value: i32,
        /// `toss`.
        "toss" => pub toss: Toss,
    }
}

impl Chance {
    /// `heads`: a coin that reads heads.
    #[must_use]
    pub fn heads(&self) -> bool {
        self.coin && self.value == 1
    }
}

fn two_seats() -> Rc<Vec<Rc<SeatState>>> {
    Rc::new(vec![Rc::new(SeatState::default()), Rc::new(SeatState::default())])
}

kotlinx_class! {
    /// The table as it is written: every property of [`DuelState`] but its place index.
    #[derive(Debug, Clone)]
    struct StateDoc {
        "cards" => cards: Rc<Cards> = Rc::default(),
        "seats" => seats: Rc<Vec<Rc<SeatState>>> = two_seats(),
        "emz" => emz: Rc<Vec<Option<i32>>> = Rc::new(vec![None, None]),
        "turn" => turn: i32 = 1,
        "active" => active: i32 = 0,
        "phase" => phase: DuelPhase = DuelPhase::Draw,
        "chain" => chain: Rc<Vec<ChainLink>> = Rc::default(),
        "arrows" => arrows: Rc<Vec<Arrow>> = Rc::default(),
        "seen" => seen: Rc<Map<i32, Rc<Set<i32>>>> = Rc::default(),
        "epoch" => epoch: Rc<Map<i32, i32>> = Rc::default(),
        "window" => window: Option<ResponseWindow> = None,
        "thinking" => thinking: Rc<Set<i32>> = Rc::default(),
        "conceded" => conceded: Option<i32> = None,
        "solo" => solo: bool = false,
        "nextUid" => next_uid: i32 = TOKEN_UIDS,
        "lastLock" => last_lock: i32 = 0,
        "proposal" => proposal: Option<Proposal> = None,
        "locks" => locks: Rc<Vec<Lock>> = Rc::default(),
        "resolved" => resolved: Rc<Vec<i32>> = Rc::default(),
        "attacks" => attacks: Rc<Vec<Attack>> = Rc::default(),
        "opening" => opening: Option<Opening> = None,
        "chance" => chance: Rc<Vec<Chance>> = Rc::default(),
    }
}

/// A place in the index, in one word: every table a move makes takes a copy of the index before it.
///
/// The low five bits say which kind of zone or pile, or that it is under a card, 0 for no place; the next 27 the zone's
/// or the pile's index, or the material's; the high half the seat, or the card it is under. [`Place::Void`] is never in
/// the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Spot(u64);

impl Spot {
    const NONE: Self = Self(0);
    const INDEX: u32 = 5;
    const WHO: u32 = 32;

    /// A zone or a pile of `who`'s, or under the card `who`, of the kind numbered `kind`, at `index`.
    fn new(kind: usize, who: i32, index: usize) -> Self {
        let kind = u64::try_from(kind).expect("a kind");
        let index = u64::try_from(index).ok().filter(|i| i >> (Self::WHO - Self::INDEX) == 0).expect("a list's index");
        Self(kind | (index << Self::INDEX) | (u64::from(who.cast_unsigned()) << Self::WHO))
    }

    fn zone(kind: ZoneKind) -> usize {
        1 + match kind {
            ZoneKind::Monster => 0,
            ZoneKind::Spell => 1,
            ZoneKind::Field => 2,
            ZoneKind::Emz => 3,
        }
    }

    fn pile(kind: PileKind) -> usize {
        5 + match kind {
            PileKind::Hand => 0,
            PileKind::Deck => 1,
            PileKind::Extra => 2,
            PileKind::Gy => 3,
            PileKind::Banished => 4,
        }
    }

    const UNDER: usize = 10;

    fn of(place: Option<Place>) -> Self {
        let at = |i: i32| usize::try_from(i).expect("a place in a list");
        match place {
            None | Some(Place::Void) => Self::NONE,
            Some(Place::Zone(z)) => Self::new(Self::zone(z.kind), z.seat, at(z.index)),
            Some(Place::Pile(p)) => Self::new(Self::pile(p.kind), p.seat, at(p.at.unwrap_or(0))),
            Some(Place::Under(u)) => Self::new(Self::UNDER, u.host, at(u.index)),
        }
    }

    /// Whether it is a zone.
    pub(crate) fn is_zone(self) -> bool {
        (1..=4).contains(&(self.0 & 31))
    }

    /// Whether it is under a card.
    pub(crate) fn is_under(self) -> bool {
        self.0 & 31 == 10
    }

    /// The same for every card of one pile, unless it is the Deck and its order is told.
    pub(crate) fn in_pile(self, ordered: bool) -> Self {
        let deck = 6;
        match self.0 & 31 {
            5..=9 if !(ordered && self.0 & 31 == deck) => Self(self.0 & !(0x07ff_ffff << Self::INDEX)),
            _ => self,
        }
    }

    /// Whether a table's key tells the two apart: not two places of one pile, unless it is the Deck and `ordered`.
    pub(crate) fn same_told(self, other: Self, ordered: bool) -> bool {
        self == other || self.in_pile(ordered) == other.in_pile(ordered)
    }

    /// The place it stands for.
    pub(crate) fn place(self) -> Option<Place> {
        let index = i32::try_from((self.0 >> Self::INDEX) & 0x07ff_ffff).expect("27 bits");
        let who = u32::try_from(self.0 >> Self::WHO).expect("the high half").cast_signed();
        let zone = |kind| Some(Place::zone(who, kind, index));
        let pile = |kind| Some(Place::pile(who, kind, Some(index)));
        match self.0 & 31 {
            1 => zone(ZoneKind::Monster),
            2 => zone(ZoneKind::Spell),
            3 => zone(ZoneKind::Field),
            4 => zone(ZoneKind::Emz),
            5 => pile(PileKind::Hand),
            6 => pile(PileKind::Deck),
            7 => pile(PileKind::Extra),
            8 => pile(PileKind::Gy),
            9 => pile(PileKind::Banished),
            10 => Some(Place::Under(super::action::Under { host: who, index })),
            _ => None,
        }
    }
}

/// What never belongs to the table: not in its file, its equality or its copy (Kotlin's `@Transient` fields).
#[derive(Debug, Default)]
pub(crate) struct Index {
    /// `asked`: how many times [`DuelState::place_of`] was asked of this table.
    asked: Cell<u8>,
    /// `byPosition`: a rules-made table's places by card position.
    by_position: OnceCell<Rc<Vec<Spot>>>,
    /// `from`: the nearest table this one was made from whose places were built.
    from: RefCell<Option<Rc<DuelState>>>,
    /// `index`: any other table's places, built by a walk.
    walked: OnceCell<Rc<Vec<Spot>>>,
    /// Not Kotlin's: a table's cards as its key hashed them ([`Hashed`]).
    hashed: RefCell<Option<Rc<Hashed>>>,
}

/// `DuelState`: the table.
#[derive(Debug)]
#[allow(missing_docs)]
pub struct DuelState {
    pub cards: Rc<Cards>,
    pub seats: Rc<Vec<Rc<SeatState>>>,
    /// The two Extra Monster Zones, left then right as seat 0 sees them.
    pub emz: Rc<Vec<Option<i32>>>,
    pub turn: i32,
    /// The seat whose turn it is.
    pub active: i32,
    pub phase: DuelPhase,
    pub chain: Rc<Vec<ChainLink>>,
    pub arrows: Rc<Vec<Arrow>>,
    /// uid -> the seats that know its face although it is hidden from them now.
    pub seen: Rc<Map<i32, Rc<Set<i32>>>>,
    /// uid -> how many times it was shuffled out of sight: a hidden card's veil changes with it.
    pub epoch: Rc<Map<i32, i32>>,
    pub window: Option<ResponseWindow>,
    pub thinking: Rc<Set<i32>>,
    pub conceded: Option<i32>,
    pub solo: bool,
    pub next_uid: i32,
    pub last_lock: i32,
    pub proposal: Option<Proposal>,
    pub locks: Rc<Vec<Lock>>,
    pub resolved: Rc<Vec<i32>>,
    pub attacks: Rc<Vec<Attack>>,
    pub opening: Option<Opening>,
    pub chance: Rc<Vec<Chance>>,
    pub(crate) index: Index,
}

impl Clone for DuelState {
    /// Kotlin's `copy()`: every property's value kept, shared; the place index not.
    fn clone(&self) -> Self {
        Self {
            cards: self.cards.clone(),
            seats: self.seats.clone(),
            emz: self.emz.clone(),
            turn: self.turn,
            active: self.active,
            phase: self.phase,
            chain: self.chain.clone(),
            arrows: self.arrows.clone(),
            seen: self.seen.clone(),
            epoch: self.epoch.clone(),
            window: self.window.clone(),
            thinking: self.thinking.clone(),
            conceded: self.conceded,
            solo: self.solo,
            next_uid: self.next_uid,
            last_lock: self.last_lock,
            proposal: self.proposal.clone(),
            locks: self.locks.clone(),
            resolved: self.resolved.clone(),
            attacks: self.attacks.clone(),
            opening: self.opening.clone(),
            chance: self.chance.clone(),
            index: Index::default(),
        }
    }
}

impl Default for DuelState {
    fn default() -> Self {
        Self::from_doc(StateDoc {
            cards: Rc::default(),
            seats: two_seats(),
            emz: Rc::new(vec![None, None]),
            turn: 1,
            active: 0,
            phase: DuelPhase::Draw,
            chain: Rc::default(),
            arrows: Rc::default(),
            seen: Rc::default(),
            epoch: Rc::default(),
            window: None,
            thinking: Rc::default(),
            conceded: None,
            solo: false,
            next_uid: TOKEN_UIDS,
            last_lock: 0,
            proposal: None,
            locks: Rc::default(),
            resolved: Rc::default(),
            attacks: Rc::default(),
            opening: None,
            chance: Rc::default(),
        })
    }
}

impl Typed for DuelState {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        StateDoc::read(element, config).map(Self::from_doc)
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        self.doc().write(config)
    }

    /// Every property but the place index, the numbers first, which tell most tables apart.
    fn same(&self, other: &Self) -> bool {
        let Self {
            cards,
            seats,
            emz,
            turn,
            active,
            phase,
            chain,
            arrows,
            seen,
            epoch,
            window,
            thinking,
            conceded,
            solo,
            next_uid,
            last_lock,
            proposal,
            locks,
            resolved,
            attacks,
            opening,
            chance,
            index: _,
        } = self;
        turn.same(&other.turn)
            && active.same(&other.active)
            && phase.same(&other.phase)
            && conceded.same(&other.conceded)
            && solo.same(&other.solo)
            && next_uid.same(&other.next_uid)
            && last_lock.same(&other.last_lock)
            && cards.same(&other.cards)
            && seats.same(&other.seats)
            && emz.same(&other.emz)
            && chain.same(&other.chain)
            && arrows.same(&other.arrows)
            && seen.same(&other.seen)
            && epoch.same(&other.epoch)
            && window.same(&other.window)
            && thinking.same(&other.thinking)
            && proposal.same(&other.proposal)
            && locks.same(&other.locks)
            && resolved.same(&other.resolved)
            && attacks.same(&other.attacks)
            && opening.same(&other.opening)
            && chance.same(&other.chance)
    }

    fn samples<M: crate::kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        StateDoc::samples(maker)
    }
}

impl DuelState {
    fn from_doc(d: StateDoc) -> Self {
        Self {
            cards: d.cards,
            seats: d.seats,
            emz: d.emz,
            turn: d.turn,
            active: d.active,
            phase: d.phase,
            chain: d.chain,
            arrows: d.arrows,
            seen: d.seen,
            epoch: d.epoch,
            window: d.window,
            thinking: d.thinking,
            conceded: d.conceded,
            solo: d.solo,
            next_uid: d.next_uid,
            last_lock: d.last_lock,
            proposal: d.proposal,
            locks: d.locks,
            resolved: d.resolved,
            attacks: d.attacks,
            opening: d.opening,
            chance: d.chance,
            index: Index::default(),
        }
    }

    fn doc(&self) -> StateDoc {
        StateDoc {
            cards: self.cards.clone(),
            seats: self.seats.clone(),
            emz: self.emz.clone(),
            turn: self.turn,
            active: self.active,
            phase: self.phase,
            chain: self.chain.clone(),
            arrows: self.arrows.clone(),
            seen: self.seen.clone(),
            epoch: self.epoch.clone(),
            window: self.window.clone(),
            thinking: self.thinking.clone(),
            conceded: self.conceded,
            solo: self.solo,
            next_uid: self.next_uid,
            last_lock: self.last_lock,
            proposal: self.proposal.clone(),
            locks: self.locks.clone(),
            resolved: self.resolved.clone(),
            attacks: self.attacks.clone(),
            opening: self.opening.clone(),
            chance: self.chance.clone(),
        }
    }

    /// `beforeTurnOne`: the opening roll is still to be decided.
    #[must_use]
    pub fn before_turn_one(&self) -> bool {
        self.opening.as_ref().is_some_and(|o| !o.decided())
    }

    /// `seat(i)`, as `seats[i]` reads it.
    ///
    /// # Errors
    ///
    /// There is no such seat, where Kotlin throws.
    pub fn seat(&self, i: i32) -> Result<&Rc<SeatState>, Thrown> {
        usize::try_from(i).ok().and_then(|i| self.seats.get(i)).ok_or(Thrown::INDEX)
    }

    /// `card(uid)`: the card, or none when it has left the duel.
    #[must_use]
    pub fn card(&self, uid: i32) -> Option<&Rc<CardInst>> {
        self.cards.get(uid)
    }

    /// `cards.getValue(uid)`.
    pub(crate) fn card_value(&self, uid: i32) -> Result<&Rc<CardInst>, Thrown> {
        self.cards.get(uid).ok_or(Thrown::NO_SUCH_ELEMENT)
    }

    /// This table, made by the rules from `parent`: its place index, when built, starts from the nearest one built
    /// before.
    pub(crate) fn made_from(self: &Rc<Self>, parent: &Rc<Self>) {
        if !Rc::ptr_eq(parent, self) && self.index.by_position.get().is_none() && self.cards.kept() {
            let from = if parent.index.by_position.get().is_some() {
                Some(parent.clone())
            } else {
                parent.index.from.borrow().clone()
            };
            *self.index.from.borrow_mut() = from;
        }
        if !Rc::ptr_eq(parent, self) && self.index.hashed.borrow().is_none() {
            *self.index.hashed.borrow_mut() = parent.hashed();
        }
    }

    /// `placeOf(uid)`: where the card is now, or none when it has left the duel.
    #[must_use]
    pub fn place_of(&self, uid: i32) -> Option<Place> {
        self.place_at(self.cards.position(uid)?)
    }

    /// [`DuelState::place_of`] of the card at a position among the cards: the same ask, its position known.
    pub(crate) fn place_at(&self, p: usize) -> Option<Place> {
        self.spot_at(p).place()
    }

    /// [`DuelState::place_at`], as the index keeps it.
    pub(crate) fn spot_at(&self, p: usize) -> Spot {
        let asked = self.index.asked.get();
        if asked < SCANS {
            self.index.asked.set(asked + 1);
            return Spot::of(self.scan(self.cards.uids()[p], self.cards.card_at(p)));
        }
        self.spots()[p]
    }

    /// The cards as the nearest table before this one that was keyed hashed them, or this one's own once it is keyed.
    pub(crate) fn hashed(&self) -> Option<Rc<Hashed>> {
        self.index.hashed.borrow().clone()
    }

    /// Keeps this table's cards as its key hashed them, for the tables made from it.
    pub(crate) fn keep_hashed(&self, hashed: Rc<Hashed>) {
        *self.index.hashed.borrow_mut() = Some(hashed);
    }

    fn walked_index(&self) -> &Rc<Vec<Spot>> {
        self.index.walked.get_or_init(|| Rc::new(self.walked()))
    }

    fn positioned(&self) -> &Rc<Vec<Spot>> {
        self.index.by_position.get_or_init(|| {
            let built = Rc::new(self.positions());
            *self.index.from.borrow_mut() = None;
            built
        })
    }

    /// The place index: every card's place by its position, as an ask past the first two reads it.
    pub(crate) fn spots(&self) -> &Rc<Vec<Spot>> {
        if self.cards.kept() { self.positioned() } else { self.walked_index() }
    }

    fn positions(&self) -> Vec<Spot> {
        let before = self.index.from.borrow().clone();
        if let Some(before) = before
            && let Some(base) = before.index.by_position.get()
            && before.cards.same_positions(&self.cards)
        {
            return self.carried(&before, base);
        }
        self.walked()
    }

    /// `carried`: the places as a walk finds them, from `before`'s, walking only the lists and cards that changed.
    fn carried(&self, before: &Self, base: &[Spot]) -> Vec<Spot> {
        let held = &self.cards;
        let mut out = base.to_vec();
        let drop = |out: &mut Vec<Spot>, uid: i32| {
            if let Some(p) = held.position(uid) {
                out[p] = Spot::NONE;
            }
        };
        for u in before.emz.iter().flatten() {
            drop(&mut out, *u);
        }
        for (s, now) in self.seats.iter().enumerate() {
            let Some(was) = before.seats.get(s) else { return self.walked() };
            if Rc::ptr_eq(now, was) {
                continue;
            }
            if !Rc::ptr_eq(&now.monsters, &was.monsters) {
                was.monsters.iter().flatten().for_each(|u| drop(&mut out, *u));
            }
            if !Rc::ptr_eq(&now.spells, &was.spells) {
                was.spells.iter().flatten().for_each(|u| drop(&mut out, *u));
            }
            if now.field != was.field
                && let Some(u) = was.field
            {
                drop(&mut out, u);
            }
            for kind in PileKind::ENTRIES {
                let old = was.pile(*kind);
                if !Rc::ptr_eq(now.pile(*kind), old) {
                    old.iter().for_each(|u| drop(&mut out, *u));
                }
            }
        }
        for (now, was) in held.values().zip(before.cards.values()) {
            if !Rc::ptr_eq(now, was) {
                was.under.iter().for_each(|u| drop(&mut out, *u));
            }
        }
        let put = |out: &mut Vec<Spot>, uid: i32, at: Spot| {
            if let Some(p) = held.position(uid)
                && out[p] == Spot::NONE
            {
                out[p] = at;
            }
        };
        for (i, u) in self.emz.iter().enumerate() {
            if let Some(u) = *u
                && let Some(p) = held.position(u)
                && out[p] == Spot::NONE
            {
                out[p] = Spot::new(Spot::zone(ZoneKind::Emz), held.card_at(p).controller, i);
            }
        }
        for (s, now) in self.seats.iter().enumerate() {
            let was = &before.seats[s];
            if Rc::ptr_eq(now, was) {
                continue;
            }
            let seat = index_of(s);
            if !Rc::ptr_eq(&now.monsters, &was.monsters) {
                for (i, u) in now.monsters.iter().enumerate() {
                    if let Some(u) = *u {
                        put(&mut out, u, Spot::new(Spot::zone(ZoneKind::Monster), seat, i));
                    }
                }
            }
            if !Rc::ptr_eq(&now.spells, &was.spells) {
                for (i, u) in now.spells.iter().enumerate() {
                    if let Some(u) = *u {
                        put(&mut out, u, Spot::new(Spot::zone(ZoneKind::Spell), seat, i));
                    }
                }
            }
            if now.field != was.field
                && let Some(u) = now.field
            {
                put(&mut out, u, Spot::new(Spot::zone(ZoneKind::Field), seat, 0));
            }
            for kind in PileKind::ENTRIES {
                let pile = now.pile(*kind);
                if !Rc::ptr_eq(pile, was.pile(*kind)) {
                    for (i, u) in pile.iter().enumerate() {
                        put(&mut out, *u, Spot::new(Spot::pile(*kind), seat, i));
                    }
                }
            }
        }
        for (host, was) in held.values().zip(before.cards.values()) {
            if Rc::ptr_eq(host, was) {
                continue;
            }
            for (i, u) in host.under.iter().enumerate() {
                put(&mut out, *u, Spot::new(Spot::UNDER, host.uid, i));
            }
        }
        out
    }

    /// `walked`: every card's place by its position, the first place a uid stands in [`DuelState::scan`]'s order.
    fn walked(&self) -> Vec<Spot> {
        let held = &self.cards;
        let mut out = vec![Spot::NONE; held.len()];
        let put = |out: &mut Vec<Spot>, uid: i32, at: Spot| {
            if let Some(p) = held.position(uid)
                && out[p] == Spot::NONE
            {
                out[p] = at;
            }
        };
        for (i, u) in self.emz.iter().enumerate() {
            if let Some(u) = *u
                && let Some(p) = held.position(u)
                && out[p] == Spot::NONE
            {
                out[p] = Spot::new(Spot::zone(ZoneKind::Emz), held.card_at(p).controller, i);
            }
        }
        for (s, seat) in self.seats.iter().enumerate() {
            let s = index_of(s);
            for (i, u) in seat.monsters.iter().enumerate() {
                if let Some(u) = *u {
                    put(&mut out, u, Spot::new(Spot::zone(ZoneKind::Monster), s, i));
                }
            }
            for (i, u) in seat.spells.iter().enumerate() {
                if let Some(u) = *u {
                    put(&mut out, u, Spot::new(Spot::zone(ZoneKind::Spell), s, i));
                }
            }
            if let Some(u) = seat.field {
                put(&mut out, u, Spot::new(Spot::zone(ZoneKind::Field), s, 0));
            }
            for kind in PileKind::ENTRIES {
                for (i, u) in seat.pile(*kind).iter().enumerate() {
                    put(&mut out, *u, Spot::new(Spot::pile(*kind), s, i));
                }
            }
        }
        for host in held.values() {
            for (i, u) in host.under.iter().enumerate() {
                put(&mut out, *u, Spot::new(Spot::UNDER, host.uid, i));
            }
        }
        out
    }

    /// `scan`: where `uid` stands, walking the table: the EMZ, then each seat's zones and piles, then every card's
    /// materials.
    fn scan(&self, uid: i32, card: &CardInst) -> Option<Place> {
        if let Some(i) = self.emz.iter().position(|u| *u == Some(uid)) {
            return Some(Place::zone(card.controller, ZoneKind::Emz, index_of(i)));
        }
        for (s, seat) in self.seats.iter().enumerate() {
            let s = index_of(s);
            if let Some(i) = seat.monsters.iter().position(|u| *u == Some(uid)) {
                return Some(Place::zone(s, ZoneKind::Monster, index_of(i)));
            }
            if let Some(i) = seat.spells.iter().position(|u| *u == Some(uid)) {
                return Some(Place::zone(s, ZoneKind::Spell, index_of(i)));
            }
            if seat.field == Some(uid) {
                return Some(Place::zone(s, ZoneKind::Field, 0));
            }
            for kind in PileKind::ENTRIES {
                if let Some(i) = seat.pile(*kind).iter().position(|u| *u == uid) {
                    return Some(Place::pile(s, *kind, Some(index_of(i))));
                }
            }
        }
        for host in self.cards.values() {
            if let Some(i) = host.under.iter().position(|u| *u == uid) {
                return Some(under(host.uid, i));
            }
        }
        None
    }

    /// `at(zone)`: the uid in a single zone. The Extra Monster Zones ignore the seat: they are shared.
    ///
    /// # Errors
    ///
    /// Any other zone of a seat the table does not have, where Kotlin throws.
    pub fn at(&self, zone: &Zone) -> Result<Option<i32>, Thrown> {
        let get = |list: &[Option<i32>]| usize::try_from(zone.index).ok().and_then(|i| list.get(i).copied()).flatten();
        Ok(match zone.kind {
            ZoneKind::Emz => get(&self.emz),
            ZoneKind::Monster => get(&self.seat(zone.seat)?.monsters),
            ZoneKind::Spell => get(&self.seat(zone.seat)?.spells),
            ZoneKind::Field => self.seat(zone.seat)?.field,
        })
    }

    /// `freeZones(seat, kind)`: the zones of `kind` on `seat`'s side with nothing in them, in order. The effects
    /// engine's (R4.2).
    ///
    /// # Errors
    ///
    /// A seat the table does not have, where Kotlin throws.
    pub fn free_zones(&self, seat: i32, kind: ZoneKind) -> Result<Vec<Zone>, Thrown> {
        let zone = |index: usize| Zone { seat, kind, index: index_of(index) };
        Ok(match kind {
            ZoneKind::Emz => (0..self.emz.len()).filter(|i| self.emz[*i].is_none()).map(zone).collect(),
            ZoneKind::Field => {
                if self.seat(seat)?.field.is_none() {
                    vec![zone(0)]
                } else {
                    Vec::new()
                }
            }
            ZoneKind::Monster | ZoneKind::Spell => {
                let side = self.seat(seat)?;
                let zones = if kind == ZoneKind::Monster { &side.monsters } else { &side.spells };
                (0..ZONES).filter(|i| zones.get(*i).copied().flatten().is_none()).map(zone).collect()
            }
        })
    }

    /// `onField()`: every uid on the field, both seats: the EMZ, then each seat's monsters, Spells & Traps and Field.
    #[must_use]
    pub fn on_field(&self) -> Vec<i32> {
        let mut out: Vec<i32> = self.emz.iter().flatten().copied().collect();
        for seat in self.seats.iter() {
            out.extend(seat.monsters.iter().flatten());
            out.extend(seat.spells.iter().flatten());
            out.extend(seat.field);
        }
        out
    }
}

/// A list's index as a place's: a list never holds more than an Int's worth.
pub(crate) fn index_of(i: usize) -> i32 {
    i32::try_from(i).expect("a list the size of an Int")
}

fn under(host: i32, i: usize) -> Place {
    Place::Under(super::action::Under { host, index: index_of(i) })
}
