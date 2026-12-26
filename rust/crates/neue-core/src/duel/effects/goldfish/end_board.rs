//! `core/duel/effects/goldfish/EndBoard.kt`: a target as it is stored ([`EndBoard`], its conditions [`BoardCond`]), and
//! `BoardCheck`, what judges one on a table and says it in words; the end board read off a table, a seat's field, its
//! Set cards and its interruptions (`Interruptions`).
//!
//! Parity lanes: `goldfish-board`, `search-value` (the board), `ai-code` (a target as stored).

use crate::duel::state::DuelState;
use crate::duel::word::Word;
use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlinx::{Config, Failure, Typed};
use crate::kotlinx_class;

use super::super::card_script::{
    Area, CardFrame, CardType, Dest, Effect, Event, Filter, Kind, Op, Opt, Pick, Rel, Step, Where, as_it_came, kept,
    lenient, written,
};
use super::super::fx_filters::{self, FxScope};
use super::super::fx_state::FxTable;
use super::target_draft::NeedKind;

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
        lenient(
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
        )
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
            Self::Unknown(raw) => Ok(as_it_came(raw)),
        }
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }

    fn samples<M: crate::kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        use board_cond as b;
        crate::kotlinx_kinds!(
            maker,
            "controls": b::Matched,
            "set": b::Count,
            "holds": b::Matched,
            "gy": b::Matched,
            "banished": b::Matched,
            "interruptions": b::Count,
            "any-of": b::AnyOf,
        )
    }
}

/// `BoardCheck.meets(t, seat, target)`: every condition holds.
#[must_use]
pub fn meets(t: &FxTable, seat: i32, target: &EndBoard) -> bool {
    target.all.iter().all(|c| holds(t, seat, c))
}

/// `BoardCheck.met(t, seat, target)`: how many of the target's conditions hold.
#[must_use]
pub fn met(t: &FxTable, seat: i32, target: &EndBoard) -> usize {
    target.all.iter().filter(|c| holds(t, seat, c)).count()
}

/// `BoardCheck.holds(t, seat, c)`.
///
/// # Panics
///
/// A seat the table does not have, where Kotlin throws.
#[must_use]
pub fn holds(t: &FxTable, seat: i32, c: &BoardCond) -> bool {
    let s = &t.state;
    let side = s.seat(seat).expect("a seat of the table");
    let matched = |uids: &[i32], m: &board_cond::Matched, seen: &dyn Fn(i32) -> bool| {
        let scope = FxScope::new(t, seat, None);
        at_least(uids.iter().filter(|u| seen(**u) && fx_filters::matches(&m.where_, **u, &scope)).count(), m.n)
    };
    match c {
        BoardCond::Controls(m) => matched(&field(t, seat), m, &|u| s.card(u).is_some_and(|c| c.face_up())),
        BoardCond::SetCards(c) => at_least(set(t, seat).len(), c.n),
        BoardCond::Holds(m) => matched(&side.hand, m, &|_| true),
        BoardCond::InGy(m) => matched(&side.gy, m, &|_| true),
        BoardCond::Banished(m) => matched(&side.banished, m, &|_| true),
        BoardCond::Interruptions(c) => at_least(groups(t, seat).len(), c.n),
        BoardCond::AnyOf(a) => a.any.iter().any(|c| holds(t, seat, c)),
        BoardCond::Unknown(_) => false,
    }
}

fn at_least(held: usize, n: i32) -> bool {
    i32::try_from(held).is_ok_and(|h| h >= n)
}

/// `BoardCheck.filters(c)`: each filter a condition judges cards by, in order.
#[must_use]
pub fn filters(c: &BoardCond) -> Vec<&Filter> {
    match c {
        BoardCond::Controls(m) | BoardCond::Holds(m) | BoardCond::InGy(m) | BoardCond::Banished(m) => vec![&m.where_],
        BoardCond::AnyOf(a) => a.any.iter().flat_map(filters).collect(),
        BoardCond::SetCards(_) | BoardCond::Interruptions(_) | BoardCond::Unknown(_) => Vec::new(),
    }
}

/// `BoardCheck.unread(target)`: it holds a condition a newer build wrote.
#[must_use]
pub fn unread(target: &EndBoard) -> bool {
    fn unread_cond(c: &BoardCond) -> bool {
        match c {
            BoardCond::Unknown(_) => true,
            BoardCond::AnyOf(a) => a.any.iter().any(unread_cond),
            _ => false,
        }
    }
    target.all.iter().any(unread_cond)
}

/// `BoardCheck.words(c, name)`: a condition said.
#[must_use]
pub fn cond_words(c: &BoardCond, name: &dyn Fn(i32) -> String) -> String {
    let s = |n: i32| if n == 1 { "" } else { "s" };
    match c {
        BoardCond::Controls(m) => format!("{} face-up {} on your field", m.n, filter_words(&m.where_, name)),
        BoardCond::SetCards(c) => format!("{} set Spell{}/Trap{}", c.n, s(c.n), s(c.n)),
        BoardCond::Holds(m) => format!("{} {} in your hand", m.n, filter_words(&m.where_, name)),
        BoardCond::InGy(m) => format!("{} {} in your GY", m.n, filter_words(&m.where_, name)),
        BoardCond::Banished(m) => format!("{} {} banished", m.n, filter_words(&m.where_, name)),
        BoardCond::Interruptions(c) => format!("{} interruption{}", c.n, s(c.n)),
        BoardCond::AnyOf(a) => {
            format!("({})", a.any.iter().map(|c| cond_words(c, name)).collect::<Vec<_>>().join(" or "))
        }
        BoardCond::Unknown(_) => "a condition a newer build wrote".to_string(),
    }
}

/// `BoardCheck.words(target, name)`: every condition said, "any board" of none.
#[must_use]
pub fn words(target: &EndBoard, name: &dyn Fn(i32) -> String) -> String {
    let all = target.all.iter().map(|c| cond_words(c, name)).collect::<Vec<_>>().join(" and ");
    if all.is_empty() { "any board".to_string() } else { all }
}

fn filter_words(f: &Filter, name: &dyn Fn(i32) -> String) -> String {
    if NeedKind::of(f) == Some(NeedKind::ExtraMonster) {
        return "Extra Deck monster(s)".to_string();
    }
    let each = |all: &[Filter], by: &str| all.iter().map(|x| filter_words(x, name)).collect::<Vec<_>>().join(by);
    match f {
        Filter::Any => "card(s)".to_string(),
        Filter::Frame(f) => {
            let lower = kotlin::lowercase(f.frame.serial_name());
            let word = lower[..1].to_uppercase() + &lower[1..];
            let monster = matches!(
                f.frame,
                CardFrame::Fusion | CardFrame::Synchro | CardFrame::Xyz | CardFrame::Link | CardFrame::Ritual
            );
            format!("{word} {}", if monster { "Monster(s)" } else { "card(s)" })
        }
        Filter::Name(n) => name(n.card),
        Filter::NameHas(w) => format!("\"{}\" card(s)", w.word),
        Filter::Kind(k) => kotlin::lowercase(k.type_.serial_name()) + "(s)",
        Filter::All(a) => each(&a.all, " "),
        Filter::AnyOf(a) => each(&a.any, " or "),
        _ => "card(s) of a kind".to_string(),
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
