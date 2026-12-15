//! `core/duel/DuelVerbs.kt`'s catalogue of what the table knows of a card ([`DuelCatalog`], [`DuelCardInfo`]), its
//! name ([`name_of`]) and its kind ([`kind_of`]): what the battle's numbers and the turn's tally read. The verbs
//! themselves are the page's, a later slice.
//!
//! Parity lane: `duel-log`.

use super::state::CardInst;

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

/// `DuelCardInfo`: as much of it as the battle and the tally read; its zone, Spell and Level facts are the verbs'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuelCardInfo {
    /// `name`.
    pub name: String,
    /// `kind`.
    pub kind: CardKind,
    /// `atk`: a monster's printed ATK, none when it has none.
    pub atk: Option<i32>,
    /// `def`.
    pub def: Option<i32>,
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

/// `DuelVerbs.kindOf(card, catalog)`: a token is a token; anything the catalogue does not know, a monster.
#[must_use]
pub fn kind_of(card: &CardInst, catalog: &dyn DuelCatalog) -> CardKind {
    if card.token { CardKind::Token } else { catalog.info(card.code).map_or(CardKind::Monster, |info| info.kind) }
}
