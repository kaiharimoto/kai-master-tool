//! `core/duel/effects/FxFacts.kt`: a card's printed facts as the engine reads them, from the pool and never from the
//! script. The facts of a passcode are read once and remembered, a miss too, as Kotlin's `FactMemo` does.
//!
//! Parity lane: `fx-facts`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::kotlin;
use crate::model::card::{Attribute, Card, CardId};
use crate::search::card_index::CardIndex;

use super::super::quick::QuickMap;
use super::super::state::CardInst;
use super::super::verbs::{CardKind, DuelCardInfo};
use super::card_script::{CardAttribute, CardFrame, CardType, ProcKind};

/// `LinkArrow`: a Link Monster's arrows, as its controller faces the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkArrow {
    /// `TOP_LEFT`.
    TopLeft,
    /// `TOP`.
    Top,
    /// `TOP_RIGHT`.
    TopRight,
    /// `LEFT`.
    Left,
    /// `RIGHT`.
    Right,
    /// `BOTTOM_LEFT`.
    BottomLeft,
    /// `BOTTOM`.
    Bottom,
    /// `BOTTOM_RIGHT`.
    BottomRight,
}

impl LinkArrow {
    /// Every arrow, in its declared order.
    pub const ENTRIES: &'static [Self] = &[
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Left,
        Self::Right,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
    ];

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "TOP_LEFT",
            Self::Top => "TOP",
            Self::TopRight => "TOP_RIGHT",
            Self::Left => "LEFT",
            Self::Right => "RIGHT",
            Self::BottomLeft => "BOTTOM_LEFT",
            Self::Bottom => "BOTTOM",
            Self::BottomRight => "BOTTOM_RIGHT",
        }
    }

    /// `dx` and `dy`.
    #[must_use]
    pub fn step(self) -> (i32, i32) {
        match self {
            Self::TopLeft => (-1, 1),
            Self::Top => (0, 1),
            Self::TopRight => (1, 1),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
            Self::BottomLeft => (-1, -1),
            Self::Bottom => (0, -1),
            Self::BottomRight => (1, -1),
        }
    }

    /// `parse(word)`: the pool's words, any case; none for a word it does not know.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        let w = kotlin::lowercase(kotlin::trim(word)).replace(['_', ' '], "-");
        Some(match w.as_str() {
            "top-left" => Self::TopLeft,
            "top" => Self::Top,
            "top-right" => Self::TopRight,
            "left" => Self::Left,
            "right" => Self::Right,
            "bottom-left" => Self::BottomLeft,
            "bottom" => Self::Bottom,
            "bottom-right" => Self::BottomRight,
            _ => return None,
        })
    }
}

/// `FxCard`: a card's printed facts. `frames` and `arrows` are sets, kept in the order first given.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct FxCard {
    pub code: i32,
    pub name: String,
    pub type_: CardType,
    pub frames: Vec<CardFrame>,
    /// A Spell's or Trap's kind as printed.
    pub sub: Option<String>,
    /// A monster's Level: never an Xyz Monster's Rank nor a Link Monster's rating.
    pub level: Option<i32>,
    pub rank: Option<i32>,
    pub link: Option<i32>,
    pub arrows: Vec<LinkArrow>,
    pub attribute: Option<CardAttribute>,
    pub race: Option<String>,
    pub atk: Option<i32>,
    pub def: Option<i32>,
    pub scale: Option<i32>,
}

impl FxCard {
    /// A card of `code`, `name` and `type_`, every other fact absent.
    #[must_use]
    pub fn new(code: i32, name: &str, type_: CardType) -> Self {
        Self {
            code,
            name: name.to_string(),
            type_,
            frames: Vec::new(),
            sub: None,
            level: None,
            rank: None,
            link: None,
            arrows: Vec::new(),
            attribute: None,
            race: None,
            atk: None,
            def: None,
            scale: None,
        }
    }

    /// `monster`.
    #[must_use]
    pub fn monster(&self) -> bool {
        self.type_ == CardType::Monster
    }

    /// `tuner`.
    #[must_use]
    pub fn tuner(&self) -> bool {
        self.frames.contains(&CardFrame::Tuner)
    }

    /// `pendulum`.
    #[must_use]
    pub fn pendulum(&self) -> bool {
        self.frames.contains(&CardFrame::Pendulum)
    }

    /// `extraDeck`: a Fusion, Synchro, Xyz or Link Monster.
    #[must_use]
    pub fn extra_deck(&self) -> bool {
        self.frames
            .iter()
            .any(|f| matches!(f, CardFrame::Fusion | CardFrame::Synchro | CardFrame::Xyz | CardFrame::Link))
    }

    /// `normal`: a Normal Monster, no effects.
    #[must_use]
    pub fn normal(&self) -> bool {
        self.frames.contains(&CardFrame::Normal) && !self.frames.contains(&CardFrame::Effect)
    }

    /// `frameProc`: the procedure an Extra Deck monster's frame names, or a Ritual Monster's.
    #[must_use]
    pub fn frame_proc(&self) -> Option<ProcKind> {
        let has = |f| self.frames.contains(&f);
        if has(CardFrame::Link) {
            Some(ProcKind::Link)
        } else if has(CardFrame::Xyz) {
            Some(ProcKind::Xyz)
        } else if has(CardFrame::Synchro) {
            Some(ProcKind::Synchro)
        } else if has(CardFrame::Fusion) {
            Some(ProcKind::Fusion)
        } else if has(CardFrame::Ritual) {
            Some(ProcKind::Ritual)
        } else {
            None
        }
    }

    /// `isSpellSub(word)`: its printed kind is `word`, ignoring case.
    #[must_use]
    pub fn is_spell_sub(&self, word: &str) -> bool {
        self.sub.as_deref().is_some_and(|s| kotlin::equals_ignore_case(s, word))
    }

    /// `lowerName`.
    pub(crate) fn lower_name(&self) -> String {
        kotlin::lowercase(&self.name)
    }
}

fn add(frames: &mut Vec<CardFrame>, f: CardFrame) {
    if !frames.contains(&f) {
        frames.push(f);
    }
}

fn vocab_attribute(a: Attribute) -> CardAttribute {
    CardAttribute::ENTRIES.iter().copied().find(|v| v.serial_name() == a.name()).unwrap_or(CardAttribute::Unknown)
}

type Lookup = Box<dyn Fn(i32) -> Option<FxCard>>;

/// `FxFacts`: the pool's facts by passcode, any printing.
pub struct FxFacts {
    lookup: Lookup,
    canon: Box<dyn Fn(i32) -> i32>,
    memo: RefCell<QuickMap<i32, Option<Rc<FxCard>>>>,
}

impl std::fmt::Debug for FxFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FxFacts")
    }
}

impl FxFacts {
    /// Facts from `lookup`, `canon` resolving a printing to its card.
    #[must_use]
    pub fn new(lookup: Lookup, canon: Box<dyn Fn(i32) -> i32>) -> Self {
        Self { lookup, canon, memo: RefCell::new(QuickMap::default()) }
    }

    /// `NONE`: no card known.
    #[must_use]
    pub fn none() -> Self {
        Self::new(Box::new(|_| None), Box::new(|c| c))
    }

    /// `get(code)`.
    #[must_use]
    pub fn get(&self, code: i32) -> Option<Rc<FxCard>> {
        if let Some(known) = self.memo.borrow().get(&code) {
            return known.clone();
        }
        let read = (self.lookup)(code).map(Rc::new);
        self.memo.borrow_mut().insert(code, read.clone());
        read
    }

    /// `canonical(code)`: the canonical passcode of any printing.
    #[must_use]
    pub fn canonical(&self, code: i32) -> i32 {
        (self.canon)(code)
    }

    /// `of(inst)`: a token's facts from itself unless the pool knows its passcode; a card's from its passcode.
    #[must_use]
    pub fn of_inst(&self, inst: &CardInst) -> Option<Rc<FxCard>> {
        if inst.token && (inst.code == 0 || self.get(inst.code).is_none()) {
            Some(Rc::new(Self::token(inst)))
        } else {
            self.get(inst.code)
        }
    }

    /// `of(card)`: one card's facts, as the pool has them.
    #[must_use]
    pub fn of_card(card: &Card) -> FxCard {
        let frame = kotlin::lowercase(&card.frame_type);
        let type_ = if frame == "spell" || kotlin::contains_ignore_case(&card.type_name, "Spell") {
            CardType::Spell
        } else if frame == "trap" || kotlin::contains_ignore_case(&card.type_name, "Trap") {
            CardType::Trap
        } else {
            CardType::Monster
        };
        let mut frames = Vec::new();
        if type_ == CardType::Monster {
            let checks = [
                (frame.starts_with("normal"), CardFrame::Normal),
                (frame.starts_with("effect"), CardFrame::Effect),
                (frame.contains("ritual"), CardFrame::Ritual),
                (frame.contains("fusion"), CardFrame::Fusion),
                (frame.contains("synchro"), CardFrame::Synchro),
                (frame.contains("xyz"), CardFrame::Xyz),
                (frame.contains("link"), CardFrame::Link),
                (frame.contains("pendulum"), CardFrame::Pendulum),
                (frame.contains("token"), CardFrame::Token),
                (kotlin::contains_ignore_case(&card.type_name, "Tuner"), CardFrame::Tuner),
            ];
            for (holds, f) in checks {
                if holds {
                    add(&mut frames, f);
                }
            }
            // An Extra Deck or Ritual monster with text is an Effect Monster unless its type line says Normal.
            if kotlin::contains_ignore_case(&card.type_name, "Effect") && !frames.contains(&CardFrame::Normal) {
                add(&mut frames, CardFrame::Effect);
            }
        }
        let monster = type_ == CardType::Monster;
        let xyz = frames.contains(&CardFrame::Xyz);
        let link = frames.contains(&CardFrame::Link);
        let not_blank = |s: &Option<String>| s.clone().filter(|r| !kotlin::is_blank(r));
        FxCard {
            code: card.id.0,
            name: card.name.clone(),
            type_,
            sub: if monster { None } else { not_blank(&card.race) },
            level: card.level.filter(|_| monster && !xyz && !link),
            rank: card.level.filter(|_| monster && xyz),
            link: card.link_value.filter(|_| monster && link),
            arrows: if link {
                let mut out = Vec::new();
                for a in card.link_markers.iter().filter_map(|w| LinkArrow::parse(w)) {
                    if !out.contains(&a) {
                        out.push(a);
                    }
                }
                out
            } else {
                Vec::new()
            },
            attribute: Some(card.attribute).filter(|a| monster && *a != Attribute::Unknown).map(vocab_attribute),
            race: if monster { not_blank(&card.race) } else { None },
            atk: card.atk.filter(|_| monster),
            def: card.def.filter(|_| monster && !link),
            scale: card.pendulum_scale.filter(|_| frames.contains(&CardFrame::Pendulum)),
            frames,
        }
    }

    /// `of(code, info)`: the duel's catalog's view of a card, what a table without the pool knows. It has no Link
    /// arrows.
    #[must_use]
    pub fn of_info(code: i32, info: &DuelCardInfo) -> FxCard {
        let type_ = match info.kind {
            CardKind::Spell | CardKind::FieldSpell => CardType::Spell,
            CardKind::Trap => CardType::Trap,
            _ => CardType::Monster,
        };
        let line = info.type_line.as_deref().map(kotlin::lowercase).unwrap_or_default();
        let mut frames = Vec::new();
        if type_ == CardType::Monster {
            if info.kind == CardKind::Token {
                add(&mut frames, CardFrame::Token);
            } else if info.link {
                add(&mut frames, CardFrame::Link);
            } else if info.xyz {
                add(&mut frames, CardFrame::Xyz);
            } else if line.contains("synchro") {
                add(&mut frames, CardFrame::Synchro);
            } else if line.contains("fusion") {
                add(&mut frames, CardFrame::Fusion);
            }
            if line.contains("ritual") {
                add(&mut frames, CardFrame::Ritual);
            }
            if info.pendulum {
                add(&mut frames, CardFrame::Pendulum);
            }
            if line.contains("tuner") {
                add(&mut frames, CardFrame::Tuner);
            }
            if line.contains("normal") && !line.contains("effect") {
                add(&mut frames, CardFrame::Normal);
            } else if info.kind != CardKind::Token {
                add(&mut frames, CardFrame::Effect);
            }
        }
        let sub = info
            .sub
            .clone()
            .filter(|_| type_ != CardType::Monster)
            .or_else(|| if info.kind == CardKind::FieldSpell { Some("Field".to_string()) } else { None });
        FxCard {
            code,
            name: info.name.clone(),
            type_,
            frames,
            sub,
            level: info.level.filter(|_| type_ == CardType::Monster && !info.xyz && !info.link),
            rank: info.level.filter(|_| info.xyz),
            link: info.link_rating,
            arrows: Vec::new(),
            attribute: info.attribute.as_deref().and_then(|a| {
                CardAttribute::ENTRIES.iter().copied().find(|v| kotlin::equals_ignore_case(v.serial_name(), a))
            }),
            race: info.race.clone(),
            atk: info.atk,
            def: info.def.filter(|_| !info.link),
            scale: info.scale,
        }
    }

    /// `token(inst)`: a token's facts from the table: its name, ATK and DEF.
    #[must_use]
    pub fn token(inst: &CardInst) -> FxCard {
        FxCard {
            frames: vec![CardFrame::Token, CardFrame::Normal],
            atk: inst.atk,
            def: inst.def,
            ..FxCard::new(inst.code, inst.name.as_deref().unwrap_or("Token"), CardType::Monster)
        }
    }

    /// `of(cards)`: facts over `cards` and their alternate artworks, any printing resolved to its card.
    #[must_use]
    pub fn of_cards(cards: &[Card]) -> Self {
        let mut by_id: HashMap<i32, Rc<Card>> = HashMap::new();
        for c in cards {
            let shared = Rc::new(c.clone());
            for id in c.passcodes() {
                by_id.insert(id.0, shared.clone());
            }
        }
        let by_id = Rc::new(by_id);
        let looked = by_id.clone();
        Self::new(
            Box::new(move |code| looked.get(&code).map(|c| Self::of_card(c))),
            Box::new(move |code| {
                crate::model::card_identity::canonical(CardId(code), |id| by_id.get(&id.0).map(Rc::as_ref)).0
            }),
        )
    }

    /// `over { index.byId(it) }`: facts over a pool shared as it is, each card read when it is first asked for.
    #[must_use]
    pub fn over(index: &Arc<CardIndex>) -> Self {
        let (looked, printings) = (index.clone(), index.clone());
        Self::new(
            Box::new(move |code| looked.by_id(CardId(code)).map(Self::of_card)),
            Box::new(move |code| crate::model::card_identity::canonical(CardId(code), |id| printings.by_id(id)).0),
        )
    }

    /// `catalog(info)`: facts from the duel's catalog, when the pool is not at hand.
    #[must_use]
    pub fn catalog(info: Box<dyn Fn(i32) -> Option<DuelCardInfo>>) -> Self {
        Self::new(Box::new(move |code| info(code).map(|i| Self::of_info(code, &i))), Box::new(|c| c))
    }
}
