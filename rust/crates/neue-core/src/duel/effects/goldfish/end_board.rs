//! `core/duel/effects/goldfish/EndBoard.kt`: the end board read off a table. Only what a turn's value reads is here,
//! a seat's field and its Set cards (`BoardCheck.field`, `BoardCheck.set`) and its interruptions (`Interruptions`),
//! and a target as it is stored ([`EndBoard`], its conditions [`BoardCond`]), which Ai's `target` packages answer.
//! Judging a target on a table is the goldfish's, a later slice.
//!
//! Parity lanes: `search-value` (the board), `ai-code` (a target as stored).

use crate::duel::state::DuelState;
use crate::duel::word::Word;
use crate::json::{Element, Object};
use crate::kotlinx::{Config, Failure, Typed};
use crate::kotlinx_class;

use super::super::card_script::{
    Area, CardType, Dest, Effect, Event, Filter, Kind, Op, Opt, Pick, Rel, Step, Where, kept, lenient, written,
};
use super::super::fx_state::FxTable;

kotlinx_class! {
    /// `EndBoard`: a target, every condition of `all` holding on the end board.
    #[derive(Debug, Clone, PartialEq)]
    pub struct EndBoard {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `deck`: the deck it is for.
        "deck" => pub deck: String,
        /// `all`.
        "all" => pub all: Vec<BoardCond> = Vec::new(),
        /// `by`: whose it is, the person's or Ai's.
        "by" => pub by: String = "person".to_string(),
        /// `at`.
        "at" => pub at: i64 = 0,
    }
}

/// The payloads of [`BoardCond`]'s subclasses.
pub mod board_cond {
    use super::{BoardCond, Filter};
    use crate::kotlinx_class;

    kotlinx_class! {
        /// Cards a filter matches, in one place, and how many at least.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Matched {
            /// `where`.
            "where" => pub where_: Filter = Filter::Any,
            /// `n`.
            "n" => pub n: i32 = 1,
        }
    }
    kotlinx_class! {
        /// How many at least.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct Count {
            /// `n`.
            "n" => pub n: i32 = 1,
        }
    }
    kotlinx_class! {
        /// `BoardCond.AnyOf`.
        #[derive(Debug, Clone, PartialEq)]
        pub struct AnyOf {
            /// `any`.
            "any" => pub any: Vec<BoardCond>,
        }
    }
}

/// `BoardCond`: one condition on the end board, read forgivingly (`LenientBoardCond`).
#[derive(Debug, Clone, PartialEq)]
pub enum BoardCond {
    /// `controls`.
    Controls(board_cond::Matched),
    /// `set`.
    SetCards(board_cond::Count),
    /// `holds`.
    Holds(board_cond::Matched),
    /// `gy`.
    InGy(board_cond::Matched),
    /// `banished`.
    Banished(board_cond::Matched),
    /// `interruptions`.
    Interruptions(board_cond::Count),
    /// `any-of`.
    AnyOf(board_cond::AnyOf),
    /// `?`: a newer build's condition, kept as written.
    Unknown(Object),
}

impl Typed for BoardCond {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        use board_cond as b;
        Ok(lenient(
            element,
            config,
            |kind, rest, config| match kind {
                "controls" => b::Matched::read(rest, config).map(Self::Controls),
                "set" => b::Count::read(rest, config).map(Self::SetCards),
                "holds" => b::Matched::read(rest, config).map(Self::Holds),
                "gy" => b::Matched::read(rest, config).map(Self::InGy),
                "banished" => b::Matched::read(rest, config).map(Self::Banished),
                "interruptions" => b::Count::read(rest, config).map(Self::Interruptions),
                "any-of" => b::AnyOf::read(rest, config).map(Self::AnyOf),
                "?" => kept(rest, config).map(Self::Unknown),
                other => Err(Failure::new(format!("{other:?} is no condition"))),
            },
            Self::Unknown,
        ))
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        match self {
            Self::Controls(c) => written("controls", c.write(config)?, config),
            Self::SetCards(c) => written("set", c.write(config)?, config),
            Self::Holds(c) => written("holds", c.write(config)?, config),
            Self::InGy(c) => written("gy", c.write(config)?, config),
            Self::Banished(c) => written("banished", c.write(config)?, config),
            Self::Interruptions(c) => written("interruptions", c.write(config)?, config),
            Self::AnyOf(c) => written("any-of", c.write(config)?, config),
            Self::Unknown(raw) => Ok(Element::Object(raw.clone())),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

/// `BoardCheck.field(t, seat)`: its Monster Zones, the Extra Monster Zone it holds, its Spell & Trap Zones and Field
/// Zone.
#[must_use]
pub fn field(t: &FxTable, seat: i32) -> Vec<i32> {
    let s: &DuelState = &t.state;
    let Ok(side) = s.seat(seat) else { return Vec::new() };
    let mut out: Vec<i32> = side.monsters.iter().flatten().copied().collect();
    out.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat)));
    out.extend(side.spells.iter().flatten().copied());
    out.extend(side.field);
    out
}

/// `BoardCheck.set(t, seat)`: its Set Spells and Traps, face-down in its Spell & Trap Zones.
#[must_use]
pub fn set(t: &FxTable, seat: i32) -> Vec<i32> {
    let s = &t.state;
    let Ok(side) = s.seat(seat) else { return Vec::new() };
    side.spells.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| !c.face_up())).collect()
}

/// `Interruptions.groups(t, seat)`: the once-per-turn groups that count, each with the card and effect that stands for
/// it, in the order first met.
#[must_use]
pub fn groups(t: &FxTable, seat: i32) -> Vec<(String, (i32, String))> {
    let s = &t.state;
    let mut out: Vec<(String, (i32, String))> = Vec::new();
    let mut consider = |uid: i32, place: Where, set: bool| {
        let Some(script) = t.script(uid) else { return };
        let Some(code) = t.code(uid) else { return };
        for e in &script.effects {
            if !e.from.0.contains(&place) {
                continue;
            }
            let usable = match e.kind {
                Kind::Quick => !set,
                Kind::Activation => set && place == Where::SpellZone && quick_or_trap(t, uid),
                Kind::Trigger => !set && e.trigger.as_ref().is_some_and(|tr| tr.on.event == Event::Activated),
                _ => false,
            };
            if !usable || !answers(e) {
                continue;
            }
            let key = match &e.opt {
                Some(Opt::ByName(o)) => format!("name:{code}:{}", o.group.as_deref().unwrap_or(&e.id)),
                Some(Opt::PerDuel) => format!("duel:{code}:{}", e.id),
                _ => format!("copy:{uid}:{}", e.id),
            };
            if !out.iter().any(|(k, _)| *k == key) {
                out.push((key, (uid, e.id.to_string())));
            }
        }
    };
    let Ok(side) = s.seat(seat) else { return out };
    let mut monsters: Vec<i32> = side.monsters.iter().flatten().copied().collect();
    monsters.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat)));
    for u in monsters {
        if s.card(u).is_some_and(|c| c.face_up()) {
            consider(u, Where::MonsterZone, false);
        }
    }
    for u in side.spells.iter().flatten().copied() {
        let face_up = s.card(u).is_some_and(|c| c.face_up());
        consider(u, Where::SpellZone, !face_up);
    }
    if let Some(u) = side.field
        && s.card(u).is_some_and(|c| c.face_up())
    {
        consider(u, Where::FieldZone, false);
    }
    for u in side.gy.iter().copied() {
        consider(u, Where::Gy, false);
    }
    out
}

/// A set card whose own activation may be used on the other player's turn: a Trap, or a Quick-Play Spell.
fn quick_or_trap(t: &FxTable, uid: i32) -> bool {
    let Some(c) = t.card(uid) else { return false };
    c.type_ == CardType::Trap || (c.type_ == CardType::Spell && c.is_spell_sub("Quick-Play"))
}

/// `Interruptions.answers(e)`: its steps negate, or destroy, banish or return a card the other player may hold.
#[must_use]
pub fn answers(e: &Effect) -> bool {
    let mut theirs: Vec<Word> = e.targets.iter().filter(|p| reaches_them(p)).filter_map(|p| p.bind.clone()).collect();
    theirs.push(Word::Known(Pick::TARGETS));
    let any_target = e.targets.iter().any(reaches_them);
    e.does.iter().any(|s| answers_step(s, &theirs, any_target))
}

fn answers_step(step: &Step, theirs: &[Word], any_target: bool) -> bool {
    let hits =
        |p: &Pick| reaches_them(p) || (p.ref_.as_ref().is_some_and(|r| theirs.iter().any(|t| t == r)) && any_target);
    match &step.op {
        Op::Negate(_) => true,
        Op::NegateEffects(o) => hits(&o.pick),
        Op::Destroy(o) => hits(&o.pick),
        Op::Banish(o) => hits(&o.pick),
        Op::Return(o) => hits(&o.pick),
        Op::Move(o) => o.to != Dest::MonsterZone && o.to != Dest::SpellZone && o.to != Dest::FieldZone && hits(&o.pick),
        Op::Choose(o) => o.options.iter().any(|opt| opt.iter().any(|s| answers_step(s, theirs, any_target))),
        Op::If(o) => o.then.iter().chain(o.otherwise.iter()).any(|s| answers_step(s, theirs, any_target)),
        _ => false,
    }
}

fn reaches_them(p: &Pick) -> bool {
    p.from.iter().any(|s| {
        (s.rel == Rel::Them || s.rel == Rel::Any)
            && matches!(
                s.area,
                Area::Monsters | Area::Spells | Area::Field | Area::Gy | Area::Banished | Area::Hand | Area::Materials
            )
    })
}
