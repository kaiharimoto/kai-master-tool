//! `core/duel/DuelVerbs.kt`: what the table knows of a card ([`DuelCatalog`], [`DuelCardInfo`]), its name
//! ([`name_of`]) and its kind ([`kind_of`]), and the verbs a player uses on one ([`DuelVerb`]): the one list a
//! right-click, a key, the inspector, the typed line and Ai all run, each turned into ordinary actions
//! ([`actions`]).
//!
//! Parity lanes: `duel-verbs`; `duel-log` for the names and kinds; `fx-moves` and `fx-facts` for the chain's verbs
//! and what they read.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx_enum;

use super::Thrown;
use super::action::{self, DuelAction, Place, Zone};
use super::effects::card_script::FxTag;
use super::effects::fx_engine::{self, Chooser, Decision};
use super::rules::{self, Outcome};
use super::shortcuts::{self, Shortcuts};
use super::state::{CardInst, DuelState, PileKind, ZoneKind};
use super::word::Word;

/// `CardKind`: what the table needs to know about a card to choose a zone for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    /// `MONSTER`.
    Monster,
    /// `EXTRA_MONSTER`.
    ExtraMonster,
    /// `SPELL`.
    Spell,
    /// `FIELD_SPELL`.
    FieldSpell,
    /// `TRAP`.
    Trap,
    /// `TOKEN`.
    Token,
}

/// `DuelCardInfo`: what the table knows of a card, as the verbs, the battle, the tally and the effects' facts read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuelCardInfo {
    /// `name`.
    pub name: String,
    /// `kind`.
    pub kind: CardKind,
    /// `pendulum`.
    pub pendulum: bool,
    /// `link`.
    pub link: bool,
    /// `sub`: a Spell's or Trap's kind as printed.
    pub sub: Option<String>,
    /// `atk`: a monster's printed ATK, none when it has none.
    pub atk: Option<i32>,
    /// `def`.
    pub def: Option<i32>,
    /// `handCost`: where the card goes as it is activated from the hand, when its own text pays with it.
    pub hand_cost: Option<PileKind>,
    /// `level`: a monster's Level, or an Xyz Monster's Rank.
    pub level: Option<i32>,
    /// `xyz`: the Level is a Rank.
    pub xyz: bool,
    /// `linkRating`.
    pub link_rating: Option<i32>,
    /// `attribute`.
    pub attribute: Option<String>,
    /// `race`.
    pub race: Option<String>,
    /// `typeLine`.
    pub type_line: Option<String>,
    /// `scale`.
    pub scale: Option<i32>,
}

impl DuelCardInfo {
    /// A card of `name` and `kind`, every other fact at its default.
    #[must_use]
    pub fn new(name: &str, kind: CardKind) -> Self {
        Self {
            name: name.to_string(),
            kind,
            pendulum: false,
            link: false,
            sub: None,
            atk: None,
            def: None,
            hand_cost: None,
            level: None,
            xyz: false,
            link_rating: None,
            attribute: None,
            race: None,
            type_line: None,
            scale: None,
        }
    }

    /// `DuelCardInfo.of(card)`: what the pool says of a card.
    #[must_use]
    pub fn of(card: &crate::model::card::Card) -> Self {
        use crate::model::card::Attribute;
        let frame = kotlin::lowercase(&card.frame_type);
        let kind = if frame.contains("token") {
            CardKind::Token
        } else if card.is_extra_deck() {
            CardKind::ExtraMonster
        } else if frame == "spell" && card.race.as_deref().is_some_and(|r| kotlin::equals_ignore_case(r, "Field")) {
            CardKind::FieldSpell
        } else if frame == "spell" {
            CardKind::Spell
        } else if frame == "trap" {
            CardKind::Trap
        } else {
            CardKind::Monster
        };
        let monster = matches!(kind, CardKind::Monster | CardKind::ExtraMonster | CardKind::Token);
        let spellish = matches!(kind, CardKind::Spell | CardKind::Trap | CardKind::FieldSpell);
        let race = card.race.clone().filter(|r| !kotlin::is_blank(r));
        Self {
            name: card.name.clone(),
            kind,
            pendulum: frame.contains("pendulum"),
            link: frame.contains("link"),
            sub: if spellish { race.clone() } else { None },
            atk: card.atk,
            def: card.def,
            hand_cost: if matches!(kind, CardKind::Monster | CardKind::ExtraMonster) {
                Self::hand_cost_of(&card.description)
            } else {
                None
            },
            level: card.level.filter(|_| monster && card.link_value.is_none() && !frame.contains("link")),
            xyz: frame.contains("xyz"),
            link_rating: card.link_value.filter(|_| monster),
            attribute: (monster && card.attribute != Attribute::Unknown).then(|| card.attribute.name().to_string()),
            race: if monster { race } else { None },
            type_line: Some(card.type_name.clone()).filter(|t| !kotlin::is_blank(t)),
            scale: card.pendulum_scale.filter(|_| frame.contains("pendulum")),
        }
    }

    /// `handCost(text)`: where a monster's text sends it from the hand to pay for its own effect, if it does.
    #[must_use]
    pub fn hand_cost_of(text: &str) -> Option<PileKind> {
        let t = kotlin::lowercase(text).replace('\n', " ");
        if DISCARDS.contains_match_in(&t) {
            Some(PileKind::Gy)
        } else if BANISHES.contains_match_in(&t) {
            Some(PileKind::Banished)
        } else {
            None
        }
    }

    /// `leavesOnResolve`: a Normal, Quick-Play or Ritual Spell, a Normal or Counter Trap, which goes to the GY once its
    /// chain is over.
    #[must_use]
    pub fn leaves_on_resolve(&self) -> bool {
        matches!(self.kind, CardKind::Spell | CardKind::Trap)
            && !self.pendulum
            && ["normal", "quick-play", "ritual", "counter"]
                .contains(&crate::kotlin::lowercase(self.sub.as_deref().unwrap_or("")).as_str())
    }
}

static DISCARDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bdiscard this card\b|\bsend this card from your hand to the (gy|graveyard)\b", false)
});
static BANISHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bbanish this card from your hand\b", false));

/// `DuelCatalog`: the pool's cards, as the duel asks about them.
pub trait DuelCatalog {
    /// `info(code)`.
    fn info(&self, code: i32) -> Option<DuelCardInfo>;
}

/// Where a [`CachedCatalog`] reads a passcode it has not been asked before.
type Source = Box<dyn Fn(i32) -> Option<DuelCardInfo>>;

/// `CachedCatalog`: a source asked once a passcode and remembered, a miss too. One per pool: a new pool is a new
/// catalogue.
pub struct CachedCatalog {
    source: Source,
    known: RefCell<HashMap<i32, Option<DuelCardInfo>>>,
    asked: Cell<i32>,
}

impl CachedCatalog {
    /// `DuelCatalog.cached(source)`.
    #[must_use]
    pub fn new(source: Source) -> Self {
        Self { source, known: RefCell::default(), asked: Cell::new(0) }
    }

    /// `asked`: how many times the source was asked.
    #[must_use]
    pub fn asked(&self) -> i32 {
        self.asked.get()
    }
}

impl std::fmt::Debug for CachedCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CachedCatalog({} known)", self.known.borrow().len())
    }
}

impl DuelCatalog for CachedCatalog {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        if let Some(known) = self.known.borrow().get(&code) {
            return known.clone();
        }
        let info = (self.source)(code);
        self.asked.set(self.asked.get() + 1);
        self.known.borrow_mut().insert(code, info.clone());
        info
    }
}

/// `NEVER_SHOWN`: the name of a card a converted replay never showed.
pub const NEVER_SHOWN: &str = "a card never shown";

/// `DuelCatalog.nameOf(card)`: a token's own name, else the catalogue's, else what can be said of it.
#[must_use]
pub fn name_of(catalog: &dyn DuelCatalog, card: &CardInst) -> String {
    if card.token
        && let Some(name) = &card.name
    {
        return name.clone();
    }
    if let Some(info) = catalog.info(card.code) {
        return info.name;
    }
    if card.token {
        "Token".to_string()
    } else if card.code == 0 {
        NEVER_SHOWN.to_string()
    } else {
        format!("#{}", card.code)
    }
}

/// `DuelVerbs.canAttack(s, seat, uid)`: in the Battle Phase, the turn player's (anyone's on a one-player table)
/// face-up Attack Position monster in a Monster Zone or an Extra Monster Zone it controls (R4.3, the battle's plan).
#[must_use]
pub fn can_attack(s: &DuelState, seat: i32, uid: i32) -> bool {
    let Some(c) = s.card(uid) else { return false };
    let at = s.place_of(uid);
    s.phase == crate::board::board_card::DuelPhase::Battle
        && (s.solo || s.active == seat)
        && matches!(at, Some(Place::Zone(z)) if z.kind == ZoneKind::Monster || z.kind == ZoneKind::Emz)
        && c.controller == seat
        && c.face_up()
        && !c.defense()
}

/// `DuelVerbs.kindOf(card, catalog)`: a token is a token; anything the catalogue does not know, a monster.
#[must_use]
pub fn kind_of(card: &CardInst, catalog: &dyn DuelCatalog) -> CardKind {
    if card.token { CardKind::Token } else { catalog.info(card.code).map_or(CardKind::Monster, |info| info.kind) }
}

/// `VerbResult`: what a verb comes to: the actions, or why not, or what it still needs.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(clippy::struct_excessive_bools)] // Kotlin's own fields.
pub struct VerbResult {
    /// `actions`.
    pub actions: Vec<DuelAction>,
    /// `problem`.
    pub problem: Option<String>,
    /// `needsHost`: it waits for the card to go under.
    pub needs_host: bool,
    /// `needsTarget`: an attack waiting for what it attacks.
    pub needs_target: bool,
    /// `fx`: a Shortcut's, the engine's tag of each action, in step; empty for a verb made by hand.
    pub fx: Vec<Option<FxTag>>,
    /// `cancelled`: a Shortcut cancelled, nothing to commit and nothing to say.
    pub cancelled: bool,
}

impl VerbResult {
    /// `VerbResult.no(why)`.
    #[must_use]
    pub fn no(why: &str) -> Self {
        Self { problem: Some(why.to_string()), ..Self::default() }
    }

    fn of(actions: Vec<DuelAction>) -> Self {
        Self { actions, ..Self::default() }
    }
}

/// `DuelVerbs.resolve(s, catalog, keep)`: the newest link leaves the chain; with the last link, every Normal or
/// Quick-Play Spell, Normal or Counter Trap of the chain still face-up in its Spell & Trap Zone goes to the GY, in the
/// order it resolved. `keep` keeps this link's card where it is.
#[must_use]
pub fn resolve(s: &DuelState, catalog: &dyn DuelCatalog, keep: bool) -> Vec<DuelAction> {
    let Some(top) = s.chain.last() else { return Vec::new() };
    let mut out = vec![DuelAction::ChainResolve];
    if keep && let Some(uid) = top.uid {
        out.push(DuelAction::Keep(action::Keep { uid }));
    }
    if s.chain.len() > 1 {
        return out;
    }
    let mut waiting: Vec<i32> = Vec::new();
    for uid in s.resolved.iter().copied().chain(top.uid.filter(|_| !keep)) {
        if !waiting.contains(&uid) {
            waiting.push(uid);
        }
    }
    for uid in waiting {
        let Some(card) = s.card(uid) else { continue };
        let leaves = card.face_up()
            && !card.token
            && matches!(s.place_of(uid), Some(Place::Zone(z)) if z.kind == ZoneKind::Spell)
            && catalog.info(card.code).is_some_and(|info| info.leaves_on_resolve());
        if leaves {
            out.push(DuelAction::Move(action::Move {
                uid,
                to: Place::pile(card.owner, PileKind::Gy, None),
                pos: None,
                how: Some(Word::Known("resolve")),
                over: false,
            }));
        }
    }
    out
}

/// `DuelVerbs.negate(s, seat, link, catalog)`: Chain Link `link` (1-based) negated by `seat`; an activated Spell or
/// Trap face-up in its zone goes to the GY with it.
#[must_use]
pub fn negate(s: &DuelState, seat: i32, link: i32, catalog: &dyn DuelCatalog) -> VerbResult {
    let l = usize::try_from(link - 1).ok().and_then(|i| s.chain.get(i));
    let Some(l) = l else {
        return VerbResult::no(&if s.chain.is_empty() {
            "There is no chain".to_string()
        } else {
            format!("There is no Chain Link {link}")
        });
    };
    if l.negated {
        return VerbResult::no(&format!("Chain Link {link} is negated already"));
    }
    let mut out = vec![DuelAction::Negate(action::Negate { seat, link })];
    if let Some(card) = l.uid.and_then(|u| s.card(u))
        && !card.token
        && card.face_up()
    {
        let spellish = matches!(kind_of(card, catalog), CardKind::Spell | CardKind::Trap | CardKind::FieldSpell);
        let zoned =
            matches!(s.place_of(card.uid), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Spell | ZoneKind::Field));
        if spellish && zoned {
            out.push(DuelAction::Move(action::Move {
                uid: card.uid,
                to: Place::pile(card.owner, PileKind::Gy, None),
                pos: None,
                how: Some(Word::Known("negate")),
                over: false,
            }));
        }
    }
    VerbResult::of(out)
}

/// `DuelVerbs.resolveAll(s, catalog)`: the whole chain resolved, newest link first, each link on the table the one
/// before left. Empty when there is no chain.
pub fn resolve_all(s: &Rc<DuelState>, catalog: &dyn DuelCatalog) -> Result<Vec<DuelAction>, Thrown> {
    let mut st = s.clone();
    let mut out = Vec::new();
    while !st.chain.is_empty() {
        let step = resolve(&st, catalog, false);
        match rules::apply_all(&st, &step, None)? {
            Ok(next) => st = next,
            Err(_) => break,
        }
        out.extend(step);
    }
    Ok(out)
}

kotlinx_enum! {
    /// `DuelVerb`: the verbs a player uses on a card.
    pub enum DuelVerb {
        /// Whatever a right-click does here.
        Default = "DEFAULT",
        /// Onto the chain.
        Activate = "ACTIVATE",
        /// Summoned, or turned face-up.
        Summon = "SUMMON",
        /// Special Summoned.
        Special = "SPECIAL",
        /// Set.
        Set = "SET",
        /// Between Attack and Defense Position.
        Position = "POSITION",
        /// Turned over.
        Flip = "FLIP",
        /// To its owner's GY.
        Grave = "GRAVE",
        /// Banished face-up.
        Banish = "BANISH",
        /// Banished face-down.
        BanishDown = "BANISH_DOWN",
        /// To its owner's hand.
        Hand = "HAND",
        /// Onto its owner's Deck.
        DeckTop = "DECK_TOP",
        /// Under its owner's Deck.
        DeckBottom = "DECK_BOTTOM",
        /// Into its owner's Deck, which is shuffled.
        DeckShuffle = "DECK_SHUFFLE",
        /// To its owner's Extra Deck.
        Extra = "EXTRA",
        /// Under another card.
        Attach = "ATTACH",
        /// Off the card it is under.
        Detach = "DETACH",
        /// Shown to the other seat.
        Reveal = "REVEAL",
        /// A counter on it.
        CounterUp = "COUNTER_UP",
        /// A counter off it.
        CounterDown = "COUNTER_DOWN",
        /// An arrow to it, or that arrow taken away.
        Target = "TARGET",
        /// Into a zone as it is, no chain link.
        Place = "PLACE",
        /// From one zone on the field to another.
        Move = "MOVE",
        /// An attack declared.
        Attack = "ATTACK",
        /// Its written effect does its moves.
        Shortcut = "SHORTCUT",
    }
}

impl DuelVerb {
    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Activate => "Activate",
            Self::Summon => "Summon",
            Self::Special => "Special Summon",
            Self::Set => "Set",
            Self::Position => "Change position",
            Self::Flip => "Flip",
            Self::Grave => "Send to GY",
            Self::Banish => "Banish",
            Self::BanishDown => "Banish face-down",
            Self::Hand => "To hand",
            Self::DeckTop => "To top of Deck",
            Self::DeckBottom => "To bottom of Deck",
            Self::DeckShuffle => "Shuffle into Deck",
            Self::Extra => "To Extra Deck",
            Self::Attach => "Attach as material",
            Self::Detach => "Detach",
            Self::Reveal => "Reveal",
            Self::CounterUp => "Add a counter",
            Self::CounterDown => "Remove a counter",
            Self::Target => "Target",
            Self::Place => "Place",
            Self::Move => "Move",
            Self::Attack => "Attack",
            Self::Shortcut => "Shortcut",
        }
    }
}

fn spellish(kind: CardKind) -> bool {
    matches!(kind, CardKind::Spell | CardKind::Trap | CardKind::FieldSpell)
}

fn monster_zone(kind: ZoneKind) -> bool {
    matches!(kind, ZoneKind::Monster | ZoneKind::Emz)
}

fn pendulum(card: &CardInst, catalog: &dyn DuelCatalog) -> bool {
    catalog.info(card.code).is_some_and(|i| i.pendulum)
}

fn link(card: &CardInst, catalog: &dyn DuelCatalog) -> bool {
    catalog.info(card.code).is_some_and(|i| i.link)
}

/// `DuelVerbs.default(s, seat, uid, catalog)`: the verb a right-click, a double-tap or Space runs on `uid`.
#[must_use]
pub fn default_verb(s: &DuelState, seat: i32, uid: i32, catalog: &dyn DuelCatalog) -> DuelVerb {
    let Some(card) = s.card(uid) else { return DuelVerb::Target };
    let kind = kind_of(card, catalog);
    match s.place_of(uid) {
        Some(Place::Zone(p)) => {
            if card.controller != seat {
                DuelVerb::Target
            } else if (s.solo || s.active == seat) && can_attack(s, seat, uid) {
                DuelVerb::Attack
            } else if !card.face_up() && monster_zone(p.kind) {
                DuelVerb::Summon
            } else if card.face_up()
                && p.kind == ZoneKind::Spell
                && kind == CardKind::Trap
                && catalog
                    .info(card.code)
                    .and_then(|i| i.sub)
                    .is_some_and(|sub| kotlin::equals_ignore_case(&sub, "Normal"))
                && !s.chain.iter().any(|l| l.uid == Some(uid))
            {
                // A Normal Trap face-up in its zone and on no chain has done its work: set it again.
                DuelVerb::Set
            } else {
                DuelVerb::Activate
            }
        }
        Some(Place::Pile(p)) => match p.kind {
            PileKind::Hand => match kind {
                CardKind::Spell | CardKind::FieldSpell => DuelVerb::Activate,
                CardKind::Trap => DuelVerb::Set,
                _ => DuelVerb::Summon,
            },
            PileKind::Deck => DuelVerb::Hand,
            PileKind::Extra => DuelVerb::Summon,
            PileKind::Gy | PileKind::Banished => {
                if p.seat == seat {
                    DuelVerb::Activate
                } else {
                    DuelVerb::Target
                }
            }
        },
        Some(Place::Under(_)) => DuelVerb::Detach,
        _ => DuelVerb::Target,
    }
}

/// `DuelVerbs.defaultWith(s, seat, uid, catalog, shortcuts, plays)`: [`default_verb`], or Shortcut at a table where
/// cards may play themselves (`plays` given, and [`Shortcuts::plays_itself`] says so).
#[must_use]
pub fn default_with(
    s: &Rc<DuelState>,
    seat: i32,
    uid: i32,
    catalog: &dyn DuelCatalog,
    shortcuts: Option<&Shortcuts>,
    plays: Option<&dyn Fn(i32) -> bool>,
) -> DuelVerb {
    if let Some(plays) = plays
        && shortcuts.is_some_and(|sc| sc.plays_itself(s, seat, uid, catalog, plays))
    {
        DuelVerb::Shortcut
    } else {
        default_verb(s, seat, uid, catalog)
    }
}

/// `DuelVerbs.UNSEEN`: what a verb that has to know a card says of one whose face the person is not shown.
pub const UNSEEN: &str = "You cannot see that card: point at it, or send it somewhere";

/// `DuelVerbs.fieldZone(card, catalog)`: why a card does not go in the Field Zone, or none when it does; no card for one whoever
/// moves it cannot see, whose words must not say what it is. One the library does not know may be a Field Spell too new for it: it
/// goes. kai (2026-12-24): "Monster can never be in the field zone (for now)". This is
/// the one place that says so. It is asked where a move is asked for, never as one is folded: a duel played before the rule
/// opens as it was.
#[must_use]
pub fn field_zone(card: Option<&CardInst>, catalog: &dyn DuelCatalog) -> Option<&'static str> {
    let Some(card) = card else { return Some("A card you cannot see can't go in the Field Zone") };
    let monster = matches!(kind_of(card, catalog), CardKind::Monster | CardKind::ExtraMonster | CardKind::Token);
    (monster && known(card, catalog)).then_some("A monster can't go in the Field Zone")
}

/// `DuelVerbs.replaced(s, seat, z)`: the card in a seat's own Field Zone, sent to its owner's GY as another takes its place;
/// none for any other zone, and where none is there.
///
/// # Errors
///
/// A zone that names a card the table does not hold.
pub fn replaced(s: &DuelState, seat: i32, z: &Zone) -> Result<Option<DuelAction>, Thrown> {
    let there = if z.kind == ZoneKind::Field && z.seat == seat { s.at(z)? } else { None };
    let Some(uid) = there else { return Ok(None) };
    let to = Place::pile(s.card_value(uid)?.owner, PileKind::Gy, None);
    Ok(Some(DuelAction::Move(action::Move { uid, to, pos: None, how: Some(Word::Known("send")), over: false })))
}

/// `DuelVerbs.known(card, catalog)`: whether a card's kind is known, and not taken for a monster's because the library has no
/// such card.
#[must_use]
pub fn known(card: &CardInst, catalog: &dyn DuelCatalog) -> bool {
    card.token || catalog.info(card.code).is_some()
}

/// `DuelVerbs.defaultTo(s, seat, uid, catalog, shown)`: [`default_verb`] for whoever is shown the card's face, or has it in
/// their own Deck, whose default is by its place alone; else what needs not know it: it is pointed at.
#[must_use]
pub fn default_to(s: &DuelState, seat: i32, uid: i32, catalog: &dyn DuelCatalog, shown: bool) -> DuelVerb {
    if shown { default_verb(s, seat, uid, catalog) } else { DuelVerb::Target }
}

/// `DuelVerbs.offeredTo(s, seat, uid, catalog, shortcuts, shown)`: [`offered`] for whoever is shown the card's face; else the
/// verbs that need not know what it is, by where it lies alone: the same list for a monster, a Spell and a Trap. One of
/// their own Deck (`own_deck`) is revealed and attached too, by effects that never look at it first.
#[must_use]
pub fn offered_to(
    s: &DuelState,
    seat: i32,
    uid: i32,
    catalog: &dyn DuelCatalog,
    shortcuts: Option<&Shortcuts>,
    shown: bool,
    own_deck: bool,
) -> Vec<DuelVerb> {
    if shown {
        return offered(s, seat, uid, catalog, shortcuts);
    }
    let mut blind = super::selection::blind_verbs(s, uid);
    if own_deck {
        blind.extend([DuelVerb::Reveal, DuelVerb::Attach]);
    }
    let all = DuelVerb::ENTRIES.iter().filter(|v| **v != DuelVerb::Target);
    std::iter::once(&DuelVerb::Target).chain(all).filter(|v| blind.contains(v)).copied().collect()
}

/// `DuelVerbs.offered(s, seat, uid, catalog, shortcuts)`: the verbs that make sense for `uid` where it is, the default
/// first, then Shortcut when `shortcuts` holds a written effect for the card.
#[must_use]
pub fn offered(
    s: &DuelState,
    seat: i32,
    uid: i32,
    catalog: &dyn DuelCatalog,
    shortcuts: Option<&Shortcuts>,
) -> Vec<DuelVerb> {
    use DuelVerb as V;
    let Some(card) = s.card(uid) else { return Vec::new() };
    let kind = kind_of(card, catalog);
    let monster = !spellish(kind);
    let extra = kind == CardKind::ExtraMonster || pendulum(card, catalog);
    let mut list = Vec::new();
    match s.place_of(uid) {
        Some(Place::Zone(p)) => {
            list.push(V::Activate);
            if monster_zone(p.kind) {
                if can_attack(s, seat, uid) {
                    list.push(V::Attack);
                }
                // Face-down, it is flipped first: a row that would only say so is none.
                list.push(if card.face_up() { V::Position } else { V::Summon });
            }
            list.extend([V::Flip, V::Target, V::Grave, V::Banish, V::BanishDown, V::Hand]);
            list.extend([V::DeckTop, V::DeckBottom, V::DeckShuffle]);
            if extra {
                list.push(V::Extra);
            }
            list.extend([V::Attach, V::CounterUp]);
            if !card.counters.0.is_empty() {
                list.push(V::CounterDown);
            }
        }
        Some(Place::Pile(p)) => {
            if p.kind == PileKind::Hand {
                if monster {
                    list.extend([V::Summon, V::Special]);
                }
                list.extend([V::Set, V::Activate]);
            } else {
                list.push(V::Activate);
                if monster {
                    list.push(V::Special);
                }
                if !monster && p.kind != PileKind::Extra {
                    list.push(V::Set);
                }
            }
            if p.kind != PileKind::Extra || pendulum(card, catalog) {
                list.push(V::Place);
            }
            if p.kind != PileKind::Hand {
                list.push(V::Hand);
            }
            if p.kind != PileKind::Gy {
                list.push(V::Grave);
            }
            if p.kind != PileKind::Banished {
                list.extend([V::Banish, V::BanishDown]);
            }
            if p.kind != PileKind::Deck {
                list.extend([V::DeckTop, V::DeckBottom, V::DeckShuffle]);
            }
            if p.kind != PileKind::Extra && extra {
                list.push(V::Extra);
            }
            list.extend([V::Attach, V::Reveal, V::Target]);
        }
        Some(Place::Under(_)) if card.extra_deck => list.extend([V::Detach, V::Extra, V::Banish]),
        Some(Place::Under(_)) => list.extend([V::Detach, V::Hand, V::Banish, V::DeckTop]),
        _ => {}
    }
    // No Extra Deck monster goes to a hand or the Deck: their keys send it back to the Extra Deck, and one row says that.
    list.retain(|v| !card.extra_deck || !matches!(v, V::Hand | V::DeckTop | V::DeckBottom | V::DeckShuffle));
    let mut out = vec![default_verb(s, seat, uid, catalog)];
    if shortcuts.is_some_and(|sc| sc.has(s, seat, uid)) {
        out.push(V::Shortcut);
    }
    for v in list {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// `DuelVerbs.zoneKind(s, seat, uid, verb, catalog)`: the kind of zone `verb` puts `uid` in, so a key can ask which
/// one; none when it puts it in none.
#[must_use]
pub fn zone_kind(s: &DuelState, seat: i32, uid: i32, verb: DuelVerb, catalog: &dyn DuelCatalog) -> Option<ZoneKind> {
    let card = s.card(uid)?;
    let kind = kind_of(card, catalog);
    let from = s.place_of(uid);
    if matches!(from, Some(Place::Zone(_))) {
        return None;
    }
    let v = if verb == DuelVerb::Default { default_verb(s, seat, uid, catalog) } else { verb };
    let hand = matches!(from, Some(Place::Pile(p)) if p.kind == PileKind::Hand);
    match (v, kind) {
        (
            DuelVerb::Summon | DuelVerb::Special | DuelVerb::Set | DuelVerb::Activate,
            CardKind::Spell | CardKind::Trap,
        ) => Some(ZoneKind::Spell),
        (
            DuelVerb::Summon | DuelVerb::Special | DuelVerb::Set | DuelVerb::Activate | DuelVerb::Place,
            CardKind::FieldSpell,
        ) => Some(ZoneKind::Field),
        (DuelVerb::Summon | DuelVerb::Special | DuelVerb::Set, _) => Some(ZoneKind::Monster),
        (DuelVerb::Place, _) => Some(ZoneKind::Spell),
        (DuelVerb::Activate, CardKind::Monster) if pendulum(card, catalog) && hand => Some(ZoneKind::Spell),
        _ => None,
    }
}

/// The chooser a verb is made with when none is given: the first choice cancels the use.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cancels;

impl Chooser for Cancels {
    fn choose(&mut self, _d: &Decision) -> Vec<i32> {
        fx_engine::CANCEL.to_vec()
    }
}

/// What a verb is made with, each what [`actions`]'s Kotlin takes by name with a default.
#[derive(Clone, Copy, Default)]
#[allow(missing_debug_implementations)]
pub struct With<'a> {
    /// `zone`: where it goes, a key's number or the zone under the pointer.
    pub zone: Option<Zone>,
    /// `host`: the card an Attach goes under, or the monster an Attack attacks.
    pub host: Option<i32>,
    /// `direct`: for an Attack, a direct one.
    pub direct: bool,
    /// `shortcuts`: the table's written effects.
    pub shortcuts: Option<&'a Shortcuts>,
    /// `effect`: for a Shortcut, which one.
    pub effect: Option<&'a str>,
    /// `over`: a Field Spell goes over the seat's own, which goes to its owner's GY, as the rules have it (B1192). Asked for by
    /// a person's own hand and by Ai's typed moves; the app's players and a match are refused as ever.
    pub over: bool,
}

const NO_MONSTER_ZONE: &str = "No free Monster Zone";
const NO_SPELL_ZONE: &str = "No free Spell & Trap Zone";
const NO_FIELD_ZONE: &str = "The Field Zone is taken";

/// `DuelVerbs.actions(s, seat, uid, verb, catalog, …)`: the actions `verb` on `uid` comes to. A problem is said in
/// words; `chooser` answers a Shortcut's choices.
#[allow(clippy::too_many_lines)] // One verb after another, as Kotlin has them.
pub fn actions(
    s: &Rc<DuelState>,
    seat: i32,
    uid: i32,
    verb: DuelVerb,
    catalog: &dyn DuelCatalog,
    with: &With<'_>,
    chooser: &mut dyn Chooser,
) -> Result<VerbResult, Thrown> {
    let Some(card) = s.card(uid) else { return Ok(VerbResult::no("No such card")) };
    let Some(from) = s.place_of(uid) else { return Ok(VerbResult::no("That card has left the duel")) };
    let kind = kind_of(card, catalog);
    let v = if verb == DuelVerb::Default { default_verb(s, seat, uid, catalog) } else { verb };
    if with.over
        && kind == CardKind::FieldSpell
        && !matches!(from, Place::Zone(_))
        && matches!(
            v,
            DuelVerb::Summon
                | DuelVerb::Special
                | DuelVerb::Set
                | DuelVerb::Activate
                | DuelVerb::Place
                | DuelVerb::Move
        )
        && let Some(first) = replaced(s, seat, &with.zone.unwrap_or(Zone { seat, kind: ZoneKind::Field, index: 0 }))?
        && let Outcome::Ok(next) = rules::apply(s, &first, Some(seat))?
    {
        // The one there gone first, the verb is made on the table that leaves.
        let mut r = actions(&next, seat, uid, v, catalog, &With { over: false, ..*with }, chooser)?;
        let lands = |a: &DuelAction| matches!(a, DuelAction::Move(m) if m.uid == uid && matches!(m.to, Place::Zone(z) if z.kind == ZoneKind::Field));
        if r.actions.iter().any(lands) {
            r.actions.insert(0, first);
            return Ok(r);
        }
    }
    let owner = card.owner;
    let move_to = |to: Place, pos: Option<CardPosition>, how: &'static str| {
        DuelAction::Move(action::Move { uid, to, pos, how: Some(Word::Known(how)), over: false })
    };
    let chain =
        || DuelAction::ChainAdd(action::ChainAdd { seat, uid: Some(uid), note: Word::default(), targets: Vec::new() });
    let position = |pos: CardPosition| VerbResult::of(vec![DuelAction::Position(action::Position { uid, pos })]);
    let zone = with.zone;
    let into = |k: ZoneKind, prefer_emz: bool| -> Result<Option<Zone>, Thrown> {
        match zone.filter(|z| z.kind == k || (k == ZoneKind::Monster && z.kind == ZoneKind::Emz)) {
            Some(z) => Ok(Some(z)),
            None => nearest_free(s, seat, k, prefer_emz),
        }
    };
    let hand = matches!(from, Place::Pile(p) if p.kind == PileKind::Hand);

    // A zone named outright is where the card goes: a verb whose kind of zone differs from the one named puts the card
    // there as it is, never somewhere else.
    if let Some(named) = zone
        && matches!(
            v,
            DuelVerb::Summon
                | DuelVerb::Special
                | DuelVerb::Set
                | DuelVerb::Activate
                | DuelVerb::Place
                | DuelVerb::Move
        )
    {
        let fits = match v {
            DuelVerb::Summon | DuelVerb::Special => monster_zone(named.kind) || spellish(kind),
            DuelVerb::Activate => {
                hand && match kind {
                    CardKind::Spell | CardKind::Trap => named.kind == ZoneKind::Spell,
                    CardKind::FieldSpell => named.kind == ZoneKind::Field,
                    // In a Pendulum Zone named, as in the one it finds by itself: put there, and no Chain Link.
                    _ => pendulum(card, catalog) && named.kind == ZoneKind::Spell && matches!(named.index, 0 | 4),
                }
            }
            _ => false,
        };
        if !fits {
            if from == Place::Zone(named) {
                return Ok(VerbResult::no("It is already there"));
            }
            if let Some(why) = field_zone(Some(card), catalog).filter(|_| named.kind == ZoneKind::Field) {
                return Ok(VerbResult::no(why));
            }
            let face = match v {
                DuelVerb::Set if monster_zone(named.kind) => Some(CardPosition::FaceDownDef),
                DuelVerb::Set => Some(CardPosition::FaceDownAtk),
                DuelVerb::Move => None,
                _ => Some(CardPosition::FaceUpAtk),
            };
            let how = if matches!(from, Place::Zone(_)) {
                "move"
            } else if v == DuelVerb::Set {
                "set"
            } else if v == DuelVerb::Activate {
                "activate"
            } else {
                "place"
            };
            let mut list = vec![move_to(Place::Zone(named), face, how)];
            if v == DuelVerb::Activate {
                list.push(chain());
            }
            return Ok(VerbResult::of(list));
        }
    }

    Ok(match v {
        DuelVerb::Default => VerbResult::no("Nothing to do"),
        DuelVerb::Summon | DuelVerb::Special => {
            if let Place::Zone(z) = from {
                if !card.face_up() && monster_zone(z.kind) {
                    position(CardPosition::FaceUpAtk)
                } else {
                    VerbResult::no("It is already on the field")
                }
            } else if spellish(kind) {
                let named = With { zone, over: with.over, ..With::default() };
                actions(s, seat, uid, DuelVerb::Activate, catalog, &named, &mut Cancels)?
            } else {
                let prefer = kind == CardKind::ExtraMonster && link(card, catalog);
                let Some(z) = into(ZoneKind::Monster, prefer)? else { return Ok(VerbResult::no(NO_MONSTER_ZONE)) };
                let how = if v == DuelVerb::Special || !hand { "special" } else { "normal" };
                VerbResult::of(vec![move_to(Place::Zone(z), Some(CardPosition::FaceUpAtk), how)])
            }
        }
        DuelVerb::Set => {
            if let Place::Zone(z) = from {
                if !card.face_up() {
                    return Ok(VerbResult::no("It is already set"));
                }
                position(if monster_zone(z.kind) { CardPosition::FaceDownDef } else { CardPosition::FaceDownAtk })
            } else {
                let (k, face, full) = match kind {
                    CardKind::Spell | CardKind::Trap => (ZoneKind::Spell, CardPosition::FaceDownAtk, NO_SPELL_ZONE),
                    CardKind::FieldSpell => (ZoneKind::Field, CardPosition::FaceDownAtk, NO_FIELD_ZONE),
                    _ => (ZoneKind::Monster, CardPosition::FaceDownDef, NO_MONSTER_ZONE),
                };
                match into(k, false)? {
                    Some(z) => VerbResult::of(vec![move_to(Place::Zone(z), Some(face), "set")]),
                    None => VerbResult::no(full),
                }
            }
        }
        DuelVerb::Activate => match from {
            Place::Zone(z) => {
                let mut out = Vec::new();
                if !card.face_up() && !monster_zone(z.kind) {
                    out.push(DuelAction::Position(action::Position { uid, pos: CardPosition::FaceUpAtk }));
                }
                out.push(chain());
                VerbResult::of(out)
            }
            _ if hand && spellish(kind) => {
                let (k, full) = if kind == CardKind::FieldSpell {
                    (ZoneKind::Field, NO_FIELD_ZONE)
                } else {
                    (ZoneKind::Spell, NO_SPELL_ZONE)
                };
                match into(k, false)? {
                    Some(z) => VerbResult::of(vec![
                        move_to(Place::Zone(z), Some(CardPosition::FaceUpAtk), "activate"),
                        chain(),
                    ]),
                    None => VerbResult::no(full),
                }
            }
            _ if hand && pendulum(card, catalog) => {
                let mut z = zone.filter(|z| z.kind == ZoneKind::Spell);
                for index in [0, 4] {
                    let scale = Zone { seat, kind: ZoneKind::Spell, index };
                    if z.is_none() && s.at(&scale)?.is_none() {
                        z = Some(scale);
                    }
                }
                match z {
                    Some(z) => VerbResult::of(vec![move_to(Place::Zone(z), Some(CardPosition::FaceUpAtk), "pendulum")]),
                    None => VerbResult::no("Both Pendulum Zones are taken"),
                }
            }
            // A monster's effect from the hand: revealed there while the chain stands, unless its own text pays with it,
            // then to the GY (or banished) as it goes on the chain.
            _ => {
                let cost = if hand { catalog.info(card.code).and_then(|i| i.hand_cost) } else { None };
                let mut out = Vec::new();
                if let Some(cost) = cost {
                    let face = (cost == PileKind::Banished).then_some(CardPosition::FaceUpAtk);
                    out.push(move_to(Place::pile(owner, cost, None), face, "activate"));
                }
                out.push(chain());
                VerbResult::of(out)
            }
        },
        DuelVerb::Position => {
            if !matches!(from, Place::Zone(z) if monster_zone(z.kind)) {
                VerbResult::no("Only a monster on the field changes position")
            } else if !card.face_up() {
                VerbResult::no("Flip it face-up first")
            } else {
                position(if card.defense() { CardPosition::FaceUpAtk } else { CardPosition::FaceUpDef })
            }
        }
        DuelVerb::Flip => match from {
            Place::Zone(z) if monster_zone(z.kind) => {
                position(if card.face_up() { CardPosition::FaceDownDef } else { CardPosition::FaceUpDef })
            }
            Place::Zone(_) => {
                position(if card.face_up() { CardPosition::FaceDownAtk } else { CardPosition::FaceUpAtk })
            }
            Place::Pile(p) if matches!(p.kind, PileKind::Banished | PileKind::Extra) => {
                let face = if card.face_up() { CardPosition::FaceDownDef } else { CardPosition::FaceUpAtk };
                VerbResult::of(vec![move_to(from, Some(face), "flip")])
            }
            _ => VerbResult::no("It cannot be turned over there"),
        },
        DuelVerb::Grave => {
            let how = if matches!(from, Place::Under(_)) { "detach" } else { "send" };
            pile_move(card, &from, PileKind::Gy, None, how, None)
        }
        DuelVerb::Banish => pile_move(card, &from, PileKind::Banished, Some(CardPosition::FaceUpAtk), "banish", None),
        DuelVerb::BanishDown => {
            pile_move(card, &from, PileKind::Banished, Some(CardPosition::FaceDownDef), "banish", None)
        }
        DuelVerb::Hand => {
            // A card added from the Deck is shown to the other player, as at a table.
            let search = matches!(from, Place::Pile(p) if p.kind == PileKind::Deck) && !card.extra_deck;
            let mut r = pile_move(card, &from, PileKind::Hand, None, if search { "search" } else { "return" }, None);
            if search && r.problem.is_none() {
                r.actions.push(DuelAction::Reveal(action::Reveal { seat: owner, uids: vec![uid], to: None }));
            }
            r
        }
        DuelVerb::DeckTop => pile_move(card, &from, PileKind::Deck, None, "return", Some(Place::TOP)),
        DuelVerb::DeckBottom => pile_move(card, &from, PileKind::Deck, None, "return", Some(Place::BOTTOM)),
        // Onto the Deck, then the Deck shuffled: one gesture, so its place is never seen.
        DuelVerb::DeckShuffle => {
            let mut r = pile_move(card, &from, PileKind::Deck, None, "shuffle", Some(Place::TOP));
            if r.problem.is_none() && !card.extra_deck {
                r.actions.push(shuffle(owner));
            }
            r
        }
        DuelVerb::Extra => {
            // A Pendulum Monster goes to the Extra Deck face-up.
            let face = pendulum(card, catalog).then_some(CardPosition::FaceUpAtk);
            pile_move(card, &from, PileKind::Extra, face, "return", None)
        }
        DuelVerb::Attach => match with.host {
            None => VerbResult { needs_host: true, ..VerbResult::default() },
            Some(host) => {
                VerbResult::of(vec![move_to(Place::Under(action::Under { host, index: -1 }), None, "attach")])
            }
        },
        DuelVerb::Detach => {
            if matches!(from, Place::Under(_)) {
                VerbResult::of(vec![move_to(Place::pile(owner, PileKind::Gy, None), None, "detach")])
            } else {
                VerbResult::no("It is not a material")
            }
        }
        DuelVerb::Reveal => {
            VerbResult::of(vec![DuelAction::Reveal(action::Reveal { seat, uids: vec![uid], to: None })])
        }
        DuelVerb::CounterUp => {
            VerbResult::of(vec![DuelAction::Counter(action::Counter { uid, delta: 1, kind: String::new() })])
        }
        DuelVerb::CounterDown => match card.counters.0.first() {
            None => VerbResult::no("It has no counters"),
            Some((kind, _)) => {
                VerbResult::of(vec![DuelAction::Counter(action::Counter { uid, delta: -1, kind: kind.clone() })])
            }
        },
        DuelVerb::Place => {
            let k = if kind == CardKind::FieldSpell { ZoneKind::Field } else { ZoneKind::Spell };
            match nearest_free(s, seat, k, false)? {
                None => VerbResult::no(if k == ZoneKind::Field { NO_FIELD_ZONE } else { NO_SPELL_ZONE }),
                Some(z) => {
                    let how = if matches!(from, Place::Zone(_)) { "move" } else { "place" };
                    VerbResult::of(vec![move_to(Place::Zone(z), Some(CardPosition::FaceUpAtk), how)])
                }
            }
        }
        DuelVerb::Move => VerbResult::no("Move it where? Name a zone: \u{201c}move it to m4\u{201d}"),
        DuelVerb::Attack => {
            if s.phase != DuelPhase::Battle {
                VerbResult::no("Attacks are declared in the Battle Phase")
            } else if !can_attack(s, seat, uid) {
                VerbResult::no("A monster you control attacks in face-up Attack Position")
            } else if with.host.is_some() || with.direct {
                VerbResult::of(vec![DuelAction::Attack(action::Attack { seat, attacker: uid, target: with.host })])
            } else {
                VerbResult { needs_target: true, ..VerbResult::default() }
            }
        }
        DuelVerb::Shortcut => match with.shortcuts {
            Some(sc) => sc.used(s, seat, uid, with.effect, chooser).verb(),
            None => VerbResult::no(shortcuts::NO_SCRIPT),
        },
        DuelVerb::Target => {
            // A second time takes the arrow away.
            let drawn = s.arrows.iter().find(|a| a.seat == seat && a.from.is_none() && a.to.contains(&uid));
            VerbResult::of(vec![DuelAction::Target(match drawn {
                None => action::Target { seat, from: None, to: vec![uid], on: true },
                Some(a) => action::Target { seat, from: None, to: a.to.clone(), on: false },
            })])
        }
    })
}

/// [`actions`] with nothing named beside the card.
pub fn plain(
    s: &Rc<DuelState>,
    seat: i32,
    uid: i32,
    verb: DuelVerb,
    catalog: &dyn DuelCatalog,
) -> Result<VerbResult, Thrown> {
    actions(s, seat, uid, verb, catalog, &With::default(), &mut Cancels)
}

pub(crate) fn shuffle(seat: i32) -> DuelAction {
    DuelAction::Shuffle(action::Shuffle { seat, pile: PileKind::Deck, salt: 0 })
}

fn pile_move(
    card: &CardInst,
    from: &Place,
    kind: PileKind,
    pos: Option<CardPosition>,
    how: &'static str,
    at: Option<i32>,
) -> VerbResult {
    // An Extra Deck monster sent to the hand or the Deck goes back to the Extra Deck, as the effects' engine puts it. Asked here
    // and not as a move is folded: a duel played before opens as it was.
    let back = card.extra_deck && matches!(kind, PileKind::Hand | PileKind::Deck);
    if back && from.is_pile(PileKind::Extra) {
        return VerbResult::no("An Extra Deck monster goes to no hand and no Deck");
    }
    let (kind, how, at) = if back { (PileKind::Extra, "return", None) } else { (kind, how, at) };
    if from.is_pile(kind) && kind != PileKind::Deck {
        return VerbResult::no("It is already there");
    }
    VerbResult::of(vec![DuelAction::Move(action::Move {
        uid: card.uid,
        to: Place::pile(card.owner, kind, at),
        pos,
        how: Some(Word::Known(how)),
        over: false,
    })])
}

/// `DuelVerbs.nearestFree(s, seat, kind, preferEmz)`: the free zone of `kind` on `seat`'s side nearest the middle, the
/// Extra Monster Zones first when asked.
pub fn nearest_free(s: &DuelState, seat: i32, kind: ZoneKind, prefer_emz: bool) -> Result<Option<Zone>, Thrown> {
    if matches!(kind, ZoneKind::Field | ZoneKind::Emz) {
        return Ok(s.free_zones(seat, kind)?.into_iter().next());
    }
    let mut order = Vec::new();
    for index in [2, 1, 3, 0, 4] {
        let z = Zone { seat, kind, index };
        if s.at(&z)?.is_none() {
            order.push(z);
        }
    }
    if kind == ZoneKind::Monster
        && prefer_emz
        && let Some(emz) = s.free_zones(seat, ZoneKind::Emz)?.into_iter().next()
    {
        return Ok(Some(emz));
    }
    Ok(order.into_iter().next())
}
