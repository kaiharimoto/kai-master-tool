//! `core/duel/DuelVerbs.kt`'s catalogue of what the table knows of a card ([`DuelCatalog`], [`DuelCardInfo`]), its
//! name ([`name_of`]) and its kind ([`kind_of`]): what the battle's numbers and the turn's tally read. Of the verbs
//! themselves, only the two the effects engine makes: a chain link resolved ([`resolve`]) and negated ([`negate`]).
//! The rest are the page's, a later slice.
//!
//! Parity lanes: `duel-log`; `fx-moves` and `fx-facts` for the chain's verbs and what they read.

use super::action::{self, DuelAction, Place};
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

/// `DuelCardInfo`: what the table knows of a card, as the battle, the tally, the chain's verbs and the effects'
/// facts read it. Its hand cost is the page's, a later slice.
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
            level: None,
            xyz: false,
            link_rating: None,
            attribute: None,
            race: None,
            type_line: None,
            scale: None,
        }
    }

    /// `DuelCardInfo.of(card)`: what the pool says of a card (R4.3, the search's catalogue). Its hand cost, read off
    /// the card's text, is the page's and is not here.
    #[must_use]
    pub fn of(card: &crate::model::card::Card) -> Self {
        use crate::kotlin;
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
            level: card.level.filter(|_| monster && card.link_value.is_none() && !frame.contains("link")),
            xyz: frame.contains("xyz"),
            link_rating: card.link_value.filter(|_| monster),
            attribute: (monster && card.attribute != Attribute::Unknown).then(|| card.attribute.name().to_string()),
            race: if monster { race } else { None },
            type_line: Some(card.type_name.clone()).filter(|t| !kotlin::is_blank(t)),
            scale: card.pendulum_scale.filter(|_| frame.contains("pendulum")),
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

/// `DuelCatalog`: the pool's cards, as the duel asks about them.
pub trait DuelCatalog {
    /// `info(code)`.
    fn info(&self, code: i32) -> Option<DuelCardInfo>;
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

/// `VerbResult`: what a verb comes to, its actions or why not. The page's other fields are a later slice's.
#[derive(Debug, Clone, PartialEq)]
pub struct VerbResult {
    /// `actions`.
    pub actions: Vec<DuelAction>,
    /// `problem`.
    pub problem: Option<String>,
}

impl VerbResult {
    fn no(why: &str) -> Self {
        Self { actions: Vec::new(), problem: Some(why.to_string()) }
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
    VerbResult { actions: out, problem: None }
}
