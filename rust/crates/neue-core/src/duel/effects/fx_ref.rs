//! `core/duel/effects/FxRef.kt`: the reference cards, fictional cards in the reserved passcode range, their facts as the
//! pool would hold them, our own scripts for them, and the tables the engine's walks play on ([`full`], [`game`],
//! [`table`]). Nothing here is a real card's text. The test helper that answers from a queue is the tests'.
//!
//! Parity lanes: `fx-book` (every script and card, as written and hashed), `fx-moves` (the tables).

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::log::{DuelGame, DuelHeader, DuelSetup, SeatSetup};
use crate::duel::rules;
use crate::duel::state::{PileKind, ZoneKind};
use crate::duel::word::Word;
use crate::model::card::{Attribute, Card, CardId};

use super::card_script::{
    Area, Ban, CardAttribute, CardFrame, CardScript, CardType, Cause, Cond, DeclareKind, Dest, Effect, Event, Filter,
    Includes, Join, Kind, Mat, NegWhat, Num, On, Op, Opt, Pick, Pos, Proc, ProcKind, Rel, Respond, Restriction, Span,
    Spot, Step, SummonRule, Timing, Trigger, Where, cond, filter, op, proc_,
};
use super::fx_facts::FxFacts;
use super::fx_fold;
use super::fx_state::{FxState, FxTable};
use super::script_book::ScriptBook;

/// `SCOUT`.
pub const SCOUT: i32 = 900_000_001;
/// `SCOUT_ALT`.
pub const SCOUT_ALT: i32 = 900_000_101;
/// `LAMP`.
pub(crate) const LAMP: i32 = 900_000_002;
/// `COLOSSUS`.
pub(crate) const COLOSSUS: i32 = 900_000_003;
/// `KNIGHT`.
pub(crate) const KNIGHT: i32 = 900_000_004;
/// `WARDEN`.
pub(crate) const WARDEN: i32 = 900_000_005;
/// `PAWN`.
pub(crate) const PAWN: i32 = 900_000_006;
/// `SPRITE`.
pub(crate) const SPRITE: i32 = 900_000_007;
/// `TINKER`.
pub(crate) const TINKER: i32 = 900_000_008;
/// `SWING`.
pub(crate) const SWING: i32 = 900_000_009;
/// `BRIDGE`.
pub(crate) const BRIDGE: i32 = 900_000_010;
/// `ARCH`.
pub(crate) const ARCH: i32 = 900_000_011;
/// `SPIDER`.
pub(crate) const SPIDER: i32 = 900_000_012;
/// `PALADIN`.
pub(crate) const PALADIN: i32 = 900_000_020;
/// `REGENT`.
pub(crate) const REGENT: i32 = 900_000_021;
/// `CHIMERA`.
pub(crate) const CHIMERA: i32 = 900_000_022;
/// `ORACLE`.
pub(crate) const ORACLE: i32 = 900_000_023;
/// `FUSION`.
pub(crate) const FUSION: i32 = 900_000_030;
/// `RITE`.
pub(crate) const RITE: i32 = 900_000_031;
/// `FLASH`.
pub(crate) const FLASH: i32 = 900_000_032;
/// `DENIAL`.
pub(crate) const DENIAL: i32 = 900_000_033;
/// `CALL`.
pub(crate) const CALL: i32 = 900_000_034;
/// `RALLY`.
pub(crate) const RALLY: i32 = 900_000_035;
/// `SEEDS`.
pub(crate) const SEEDS: i32 = 900_000_036;
/// `EDICT`.
pub(crate) const EDICT: i32 = 900_000_037;
/// `CROSSROADS`.
pub(crate) const CROSSROADS: i32 = 900_000_038;
/// `SNARE`.
pub(crate) const SNARE: i32 = 900_000_039;
/// `ECHO`.
pub const ECHO: i32 = 900_000_040;
/// `MANDATE`.
pub(crate) const MANDATE: i32 = 900_000_041;
/// `EMBER`.
pub(crate) const EMBER: i32 = 900_000_042;
/// `PURGE`.
pub(crate) const PURGE: i32 = 900_000_043;
/// `MILL`.
pub(crate) const MILL: i32 = 900_000_044;
/// `SIEVE`.
pub(crate) const SIEVE: i32 = 900_000_045;
/// `OFFERING`.
pub(crate) const OFFERING: i32 = 900_000_046;
/// `WARD`.
pub(crate) const WARD: i32 = 900_000_047;
/// `OATH`.
pub(crate) const OATH: i32 = 900_000_048;
/// `LORD`.
pub(crate) const LORD: i32 = 900_000_049;
/// `BEACON`.
pub(crate) const BEACON: i32 = 900_000_050;
/// `GROUNDS`.
pub(crate) const GROUNDS: i32 = 900_000_051;
/// `VEIL`.
pub(crate) const VEIL: i32 = 900_000_052;

#[allow(clippy::too_many_arguments)]
pub(super) fn monster(
    id: i32,
    name: &str,
    frame: &str,
    type_name: &str,
    level: Option<i32>,
    attr: Attribute,
    race: &str,
    atk: i32,
    def: Option<i32>,
    link: Option<i32>,
    arrows: &[&str],
    scale: Option<i32>,
    alts: &[i32],
) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        type_name: type_name.to_string(),
        frame_type: frame.to_string(),
        race: Some(race.to_string()),
        attribute: attr,
        atk: Some(atk),
        def,
        level,
        link_value: link,
        link_markers: arrows.iter().map(|a| (*a).to_string()).collect(),
        pendulum_scale: scale,
        alternate_ids: alts.iter().map(|a| CardId(*a)).collect(),
        ..Card::default()
    }
}

#[allow(clippy::too_many_arguments)] // `FxRef.monster`'s own, a monster with no arrows.
pub(super) fn plain(
    id: i32,
    name: &str,
    frame: &str,
    type_name: &str,
    level: i32,
    attr: Attribute,
    race: &str,
    atk: i32,
    def: i32,
) -> Card {
    monster(id, name, frame, type_name, Some(level), attr, race, atk, Some(def), None, &[], None, &[])
}

pub(super) fn spell(id: i32, name: &str, sub: &str) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        type_name: "Spell Card".to_string(),
        frame_type: "spell".to_string(),
        race: Some(sub.to_string()),
        ..Card::default()
    }
}

fn trap(id: i32, name: &str, sub: &str) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        type_name: "Trap Card".to_string(),
        frame_type: "trap".to_string(),
        race: Some(sub.to_string()),
        ..Card::default()
    }
}

/// `cards`: the reference cards, as the pool would hold them.
#[must_use]
#[allow(clippy::too_many_lines)] // Kotlin's table of made-up cards, one card a few lines, as `FxRef.cards` lists them.
pub fn cards() -> Vec<Card> {
    use Attribute::{Dark, Earth, Fire, Light, Water, Wind};
    vec![
        monster(
            SCOUT,
            "Example Scout",
            "effect",
            "Effect Monster",
            Some(4),
            Light,
            "Warrior",
            1600,
            Some(1000),
            None,
            &[],
            None,
            &[SCOUT_ALT],
        ),
        plain(LAMP, "Example Lamp", "effect", "Tuner Effect Monster", 3, Light, "Spellcaster", 1000, 1000),
        plain(COLOSSUS, "Example Colossus", "effect", "Effect Monster", 7, Dark, "Dragon", 2600, 2000),
        plain(KNIGHT, "Example Knight", "effect", "Effect Monster", 6, Earth, "Warrior", 2100, 1500),
        plain(WARDEN, "Example Warden", "effect", "Effect Monster", 4, Dark, "Fiend", 1800, 0),
        plain(PAWN, "Example Pawn", "normal", "Normal Monster", 4, Earth, "Warrior", 1500, 1200),
        plain(SPRITE, "Plain Sprite", "normal", "Normal Tuner Monster", 2, Wind, "Fairy", 800, 400),
        plain(TINKER, "Example Tinker", "effect", "Effect Monster", 3, Fire, "Machine", 1200, 800),
        monster(
            SWING,
            "Example Swing",
            "effect_pendulum",
            "Pendulum Effect Monster",
            Some(4),
            Wind,
            "Spellcaster",
            1400,
            Some(1400),
            None,
            &[],
            Some(4),
            &[],
        ),
        monster(
            BRIDGE,
            "Example Bridge",
            "link",
            "Link Monster",
            None,
            Light,
            "Cyberse",
            1500,
            None,
            Some(2),
            &["Bottom-Left", "Bottom-Right"],
            None,
            &[],
        ),
        monster(
            ARCH,
            "Example Arch",
            "link",
            "Link Effect Monster",
            None,
            Dark,
            "Cyberse",
            2300,
            None,
            Some(3),
            &["Top", "Left", "Right"],
            None,
            &[],
        ),
        monster(
            SPIDER,
            "Example Spider",
            "link",
            "Link Monster",
            None,
            Earth,
            "Insect",
            800,
            None,
            Some(1),
            &["Bottom"],
            None,
            &[],
        ),
        plain(PALADIN, "Example Paladin", "synchro", "Synchro Effect Monster", 7, Light, "Warrior", 2500, 2000),
        plain(REGENT, "Example Regent", "xyz", "Xyz Effect Monster", 4, Dark, "Warrior", 2200, 1800),
        plain(CHIMERA, "Example Chimera", "fusion", "Fusion Effect Monster", 8, Light, "Beast", 2800, 2400),
        plain(ORACLE, "Example Oracle", "ritual", "Ritual Effect Monster", 6, Light, "Spellcaster", 2300, 2000),
        spell(FUSION, "Example Fusion", "Normal"),
        spell(RITE, "Example Rite", "Ritual"),
        spell(FLASH, "Example Flash", "Quick-Play"),
        trap(DENIAL, "Example Denial", "Counter"),
        spell(CALL, "Example Call", "Normal"),
        spell(RALLY, "Example Rally", "Normal"),
        spell(SEEDS, "Example Seeds", "Normal"),
        spell(EDICT, "Example Edict", "Continuous"),
        spell(CROSSROADS, "Example Crossroads", "Normal"),
        trap(SNARE, "Example Snare", "Normal"),
        plain(ECHO, "Example Echo", "effect", "Effect Monster", 3, Dark, "Fiend", 1100, 900),
        plain(MANDATE, "Example Mandate", "effect", "Effect Monster", 2, Earth, "Rock", 600, 1500),
        plain(EMBER, "Example Ember", "effect", "Effect Monster", 3, Fire, "Pyro", 1300, 500),
        spell(PURGE, "Example Purge", "Normal"),
        spell(MILL, "Example Mill", "Normal"),
        spell(SIEVE, "Example Sieve", "Normal"),
        spell(OFFERING, "Example Offering", "Normal"),
        plain(WARD, "Example Ward", "effect", "Tuner Effect Monster", 3, Light, "Fairy", 0, 1800),
        plain(VEIL, "Example Veil", "effect", "Tuner Effect Monster", 1, Light, "Spellcaster", 0, 0),
        spell(OATH, "Example Oath", "Normal"),
        plain(LORD, "Example Lord", "xyz", "Xyz Effect Monster", 4, Light, "Warrior", 2400, 2000),
        plain(BEACON, "Example Beacon", "effect", "Effect Monster", 4, Water, "Aqua", 1500, 1500),
        spell(GROUNDS, "Example Grounds", "Field"),
    ]
}

// ---- the vocabulary, written short ------------------------------------------------------------------------------

pub(super) fn you(a: Area) -> Spot {
    Spot::new(Rel::You, a)
}

fn them(a: Area) -> Spot {
    Spot::new(Rel::Them, a)
}

fn example() -> Filter {
    Filter::NameHas(filter::NameHas { word: "Example".to_string() })
}

pub(super) fn monster_kind() -> Filter {
    Filter::Kind(filter::Kind { type_: CardType::Monster, sub: None })
}

pub(super) fn all(f: Vec<Filter>) -> Filter {
    Filter::All(filter::All { all: f })
}

pub(super) fn level(min: Option<i32>, max: Option<i32>) -> Filter {
    Filter::Level(filter::Spanned { span: Span { min, max } })
}

pub(super) fn frame(f: CardFrame) -> Filter {
    Filter::Frame(filter::Frame { frame: f })
}

pub(super) fn steps(ops: Vec<Op>) -> Vec<Step> {
    ops.into_iter().map(|o| Step::new(o, Join::And)).collect()
}

pub(super) fn from(places: &[Where]) -> crate::kotlinx::Set<Where> {
    crate::kotlinx::Set(places.to_vec())
}

pub(super) fn spell_or_hand() -> crate::kotlinx::Set<Where> {
    from(&[Where::Hand, Where::SpellZone])
}

pub(super) fn pick_from(spots: Vec<Spot>, where_: Filter) -> Pick {
    Pick { from: spots, where_, ..Pick::default() }
}

pub(super) fn picked(pick: Pick) -> op::Picked {
    op::Picked { pick }
}

pub(super) fn effect(id: &str, label: &str, kind: Kind) -> Effect {
    Effect { label: label.into(), ..Effect::of(id, kind) }
}

fn script(card: i32, name: &str) -> CardScript {
    CardScript {
        card,
        vocab: super::card_script::FxVocab::VERSION,
        name: name.to_string(),
        text: String::new(),
        also_named: Vec::new(),
        summon: None,
        effects: Vec::new(),
        unsupported: Vec::new(),
        notes: String::new(),
        source: String::new(),
    }
}

pub(super) fn with(card: i32, name: &str, summon: Option<SummonRule>, effects: Vec<Effect>) -> CardScript {
    CardScript { summon, effects, ..script(card, name) }
}

pub(super) fn rule(procs: Vec<Proc>) -> SummonRule {
    SummonRule { normal: false, procs, ..SummonRule::default() }
}

fn lp(rel: Rel, n: i32) -> Op {
    Op::Lp(op::Lp { rel, delta: Num::Const(n) })
}

pub(super) fn draw() -> Op {
    Op::Draw(op::Draw { n: 1, rel: Rel::You })
}

pub(super) fn trigger(on: On) -> Trigger {
    Trigger { on, self_: true, about: None, timing: Timing::If, optional: true }
}

pub(super) fn on(event: Event) -> On {
    On { event, from: None, cause: None, summon: Vec::new() }
}

/// `scripts`: the reference scripts of part one, the summons and the Spells and Traps.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn scripts() -> Vec<CardScript> {
    vec![
        // D.md §2.5½'s example, as its sketch reads.
        with(
            SCOUT,
            "Example Scout",
            None,
            vec![
                Effect {
                    from: from(&[Where::MonsterZone]),
                    trigger: Some(trigger(On {
                        summon: vec![ProcKind::Normal, ProcKind::Special],
                        ..on(Event::Summoned)
                    })),
                    opt: Some(Opt::by_name()),
                    does: steps(vec![Op::Add(picked(pick_from(
                        vec![you(Area::Deck)],
                        all(vec![example(), monster_kind(), level(Some(1), Some(4))]),
                    )))]),
                    ..effect("e1", "Search", Kind::Trigger)
                },
                Effect {
                    from: from(&[Where::Gy]),
                    opt: Some(Opt::by_name()),
                    condition: Some(Cond::Turn(cond::Turn { whose: Rel::Them })),
                    cost: steps(vec![Op::Banish(op::Banish { pick: Pick::of_ref(Pick::SELF), face_down: false })]),
                    targets: vec![Pick {
                        bind: Some(Word::Known("t")),
                        ..pick_from(vec![them(Area::Monsters)], Filter::FaceUp)
                    }],
                    does: steps(vec![Op::Return(op::Return { pick: Pick::of_ref("t"), to: Dest::Hand })]),
                    ..effect("e2", "Bounce", Kind::Quick)
                },
            ],
        ),
        with(
            LAMP,
            "Example Lamp",
            Some(SummonRule {
                procs: vec![Proc::Inherent(proc_::Inherent {
                    from: Where::Hand,
                    condition: Some(Cond::NoMonsters(cond::NoMonsters { seat: Rel::You })),
                    cost: Vec::new(),
                    opt: Some(Opt::by_name()),
                    pos: Pos::Either,
                })],
                ..SummonRule::default()
            }),
            vec![Effect {
                from: from(&[Where::MonsterZone]),
                opt: Some(Opt::by_name()),
                does: steps(vec![Op::Send(picked(pick_from(vec![you(Area::Deck)], example())))]),
                ..effect("e1", "Send", Kind::Ignition)
            }],
        ),
        script(COLOSSUS, "Example Colossus"),
        // "Can be Normal Summoned without Tributing": its rule says none.
        with(KNIGHT, "Example Knight", Some(SummonRule { tributes: Some(0), ..SummonRule::default() }), Vec::new()),
        with(
            WARDEN,
            "Example Warden",
            Some(SummonRule {
                normal: false,
                must_first_be: Some(ProcKind::Inherent),
                once_per_turn: true,
                procs: vec![Proc::Inherent(proc_::Inherent {
                    from: Where::Hand,
                    condition: Some(Cond::Controls(cond::Controls {
                        where_: example(),
                        n: Num::Const(1),
                        seat: Rel::You,
                    })),
                    cost: Vec::new(),
                    opt: None,
                    pos: Pos::Defense,
                })],
                tributes: None,
            }),
            Vec::new(),
        ),
        with(
            TINKER,
            "Example Tinker",
            None,
            vec![Effect {
                from: from(&[Where::MonsterZone]),
                opt: Some(Opt::PerCopy),
                targets: vec![Pick {
                    bind: Some(Word::Known("t")),
                    ..pick_from(vec![you(Area::Monsters)], all(vec![Filter::FaceUp, level(Some(1), None)]))
                }],
                does: steps(vec![Op::ChangeLevel(op::ChangeLevel {
                    pick: Pick::of_ref("t"),
                    to: None,
                    by: Some(Num::Const(1)),
                    until: crate::duel::state::UNTIL_TURN.to_string(),
                })]),
                ..effect("e1", "Tune", Kind::Ignition)
            }],
        ),
        script(SWING, "Example Swing"),
        with(
            BRIDGE,
            "Example Bridge",
            Some(rule(vec![Proc::Link(proc_::Link { min: 2, max: 2, each: Filter::Any, also: None })])),
            Vec::new(),
        ),
        with(
            ARCH,
            "Example Arch",
            Some(rule(vec![Proc::Link(proc_::Link {
                min: 2,
                max: 3,
                each: frame(CardFrame::Effect),
                also: Some(example()),
            })])),
            Vec::new(),
        ),
        with(
            SPIDER,
            "Example Spider",
            Some(rule(vec![Proc::Link(proc_::Link { min: 1, max: 1, each: level(None, Some(4)), also: None })])),
            Vec::new(),
        ),
        with(
            PALADIN,
            "Example Paladin",
            Some(rule(vec![Proc::Synchro(proc_::Synchro {
                tuner: Mat { n: 1, where_: frame(CardFrame::Tuner), up_to: false, more: false },
                others: Mat {
                    n: 1,
                    where_: Filter::Not(filter::Not { not: Box::new(frame(CardFrame::Tuner)) }),
                    up_to: false,
                    more: true,
                },
            })])),
            Vec::new(),
        ),
        with(
            REGENT,
            "Example Regent",
            Some(rule(vec![Proc::Xyz(proc_::Xyz { n: 2, each: Filter::Any, max: Some(3) })])),
            Vec::new(),
        ),
        with(
            CHIMERA,
            "Example Chimera",
            Some(SummonRule {
                must_first_be: Some(ProcKind::Fusion),
                ..rule(vec![Proc::Fusion(proc_::Fusion {
                    materials: vec![
                        Mat { n: 1, where_: Filter::Name(filter::Name { card: SCOUT }), up_to: false, more: false },
                        Mat {
                            n: 1,
                            where_: Filter::Attribute(filter::Attribute {
                                any: crate::kotlinx::Set(vec![CardAttribute::Light]),
                            }),
                            up_to: false,
                            more: false,
                        },
                    ],
                })])
            }),
            Vec::new(),
        ),
        with(
            ORACLE,
            "Example Oracle",
            Some(SummonRule { must_first_be: Some(ProcKind::Ritual), ..rule(vec![Proc::Ritual]) }),
            Vec::new(),
        ),
        with(
            FUSION,
            "Example Fusion",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: steps(vec![Op::FusionSummon(op::FusionSummon {
                    fusion: all(vec![frame(CardFrame::Fusion), example()]),
                    materials_from: op::hand_and_monsters(),
                })]),
                ..effect("e1", "Fuse", Kind::Activation)
            }],
        ),
        with(
            RITE,
            "Example Rite",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: steps(vec![Op::RitualSummon(op::RitualSummon {
                    ritual: Filter::Name(filter::Name { card: ORACLE }),
                    tributes_from: op::hand_and_monsters(),
                    levels: super::card_script::LevelRule::AtLeast,
                    from: vec![you(Area::Hand)],
                })]),
                ..effect("e1", "Rite", Kind::Activation)
            }],
        ),
        with(
            FLASH,
            "Example Flash",
            None,
            vec![Effect {
                from: spell_or_hand(),
                targets: vec![Pick {
                    bind: Some(Word::Known("t")),
                    ..pick_from(vec![Spot::new(Rel::Any, Area::Monsters)], all(vec![Filter::FaceUp, monster_kind()]))
                }],
                does: steps(vec![Op::Destroy(picked(Pick::of_ref("t")))]),
                ..effect("e1", "Destroy", Kind::Activation)
            }],
        ),
        with(
            DENIAL,
            "Example Denial",
            None,
            vec![Effect {
                from: from(&[Where::SpellZone]),
                respond: Some(Respond { seat: Rel::Them, about: None, includes: vec![Includes::SpecialSummon] }),
                cost: steps(vec![Op::PayLp(op::PayLp { n: Num::Const(1000) })]),
                does: vec![
                    Step::new(
                        Op::Negate(op::Negate {
                            what: NegWhat::Activation,
                            link: super::card_script::LinkRef::Answered,
                            bind: Some(Word::Known("n")),
                        }),
                        Join::And,
                    ),
                    Step::new(Op::Destroy(picked(Pick::of_ref("n"))), Join::AndIfYouDo),
                ],
                ..effect("e1", "Negate", Kind::Activation)
            }],
        ),
        with(
            CALL,
            "Example Call",
            None,
            vec![Effect {
                from: spell_or_hand(),
                opt: Some(Opt::ByName(super::card_script::opt::ByName {
                    times: 1,
                    group: Some(Opt::CARD.to_string()),
                    activate: false,
                })),
                does: steps(vec![Op::SpecialSummon(op::SpecialSummon {
                    pick: pick_from(vec![you(Area::Deck)], all(vec![example(), monster_kind(), level(None, Some(4))])),
                    pos: Pos::Either,
                })]),
                leaves: vec![Restriction {
                    ban: Ban::SpecialSummonFromExtra,
                    except: Some(frame(CardFrame::Synchro)),
                    seat: Rel::You,
                    until: crate::duel::state::UNTIL_TURN.to_string(),
                }],
                ..effect("e1", "Call", Kind::Activation)
            }],
        ),
        with(
            RALLY,
            "Example Rally",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: steps(vec![Op::NormalSummonAgain(op::NormalSummonAgain { filter: example() })]),
                ..effect("e1", "Rally", Kind::Activation)
            }],
        ),
        with(
            SEEDS,
            "Example Seeds",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: steps(vec![Op::Token(op::Token {
                    name: "Seed Token".to_string(),
                    attribute: Some(CardAttribute::Earth),
                    race: Some("Plant".to_string()),
                    level: Some(1),
                    atk: 0,
                    def: 0,
                    n: 2,
                    pos: Pos::Defense,
                    rel: Rel::You,
                })]),
                ..effect("e1", "Seeds", Kind::Activation)
            }],
        ),
        with(
            EDICT,
            "Example Edict",
            None,
            vec![
                Effect { from: spell_or_hand(), ..effect("e1", "Activate", Kind::Activation) },
                Effect {
                    from: from(&[Where::SpellZone]),
                    leaves: vec![Restriction {
                        ban: Ban::SpecialSummon,
                        except: Some(example()),
                        seat: Rel::Them,
                        until: crate::duel::state::UNTIL_TURN.to_string(),
                    }],
                    ..effect("e2", "No summons", Kind::Continuous)
                },
            ],
        ),
        with(
            CROSSROADS,
            "Example Crossroads",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: steps(vec![
                    Op::Choose(op::Choose {
                        options: vec![steps(vec![draw()]), steps(vec![lp(Rel::You, 1000)])],
                        who: Rel::You,
                        labels: vec!["Draw 1".to_string(), "Gain 1000 LP".to_string()],
                    }),
                    Op::If(op::If {
                        cond: Cond::Controls(cond::Controls { where_: example(), n: Num::Const(2), seat: Rel::You }),
                        then: steps(vec![draw()]),
                        otherwise: Vec::new(),
                    }),
                ]),
                ..effect("e1", "Choose", Kind::Activation)
            }],
        ),
        with(
            SNARE,
            "Example Snare",
            None,
            vec![Effect {
                from: from(&[Where::SpellZone]),
                targets: vec![Pick {
                    bind: Some(Word::Known("t")),
                    ..pick_from(vec![them(Area::Monsters)], Filter::Any)
                }],
                does: steps(vec![Op::Banish(op::Banish { pick: Pick::of_ref("t"), face_down: false })]),
                ..effect("e1", "Snare", Kind::Activation)
            }],
        ),
    ]
}

/// The chain's and the steps' reference cards: triggers of each timing, costs, a hand trap, a declaration.
#[allow(clippy::too_many_lines)]
fn chain_scripts() -> Vec<CardScript> {
    let gy = || from(&[Where::Gy]);
    vec![
        // A Field Spell: activated, gain 100 LP.
        with(
            GROUNDS,
            "Example Grounds",
            None,
            vec![Effect {
                from: from(&[Where::Hand, Where::FieldZone]),
                does: steps(vec![lp(Rel::You, 100)]),
                ..effect("e1", "Grounds", Kind::Activation)
            }],
        ),
        // "When this card is sent to the GY: you can draw 1." An optional WHEN trigger: it can miss the timing.
        with(
            ECHO,
            "Example Echo",
            None,
            vec![Effect {
                from: gy(),
                opt: Some(Opt::by_name()),
                trigger: Some(Trigger { timing: Timing::When, optional: true, ..trigger(on(Event::SentToGy)) }),
                does: steps(vec![draw()]),
                ..effect("e1", "Draw", Kind::Trigger)
            }],
        ),
        // "If this card is sent to the GY: gain 500 LP." Mandatory, IF: never misses the timing.
        with(
            MANDATE,
            "Example Mandate",
            None,
            vec![Effect {
                from: gy(),
                trigger: Some(Trigger { timing: Timing::If, optional: false, ..trigger(on(Event::SentToGy)) }),
                does: steps(vec![lp(Rel::You, 500)]),
                ..effect("e1", "Mend", Kind::Trigger)
            }],
        ),
        // "If this card is sent to the GY by a card effect: you can inflict 300 damage." Not by a cost.
        with(
            EMBER,
            "Example Ember",
            None,
            vec![Effect {
                from: gy(),
                trigger: Some(Trigger {
                    timing: Timing::If,
                    optional: true,
                    ..trigger(On { cause: Some(Cause::Effect), ..on(Event::SentToGy) })
                }),
                does: steps(vec![lp(Rel::Them, -300)]),
                ..effect("e1", "Rekindle", Kind::Trigger)
            }],
        ),
        // Destroy every monster on the field.
        with(
            PURGE,
            "Example Purge",
            None,
            vec![Effect {
                from: spell_or_hand(),
                condition: Some(Cond::Controls(cond::Controls {
                    where_: monster_kind(),
                    n: Num::Const(1),
                    seat: Rel::Any,
                })),
                does: steps(vec![Op::Destroy(picked(Pick {
                    all: true,
                    from: vec![Spot::new(Rel::Any, Area::Monsters)],
                    ..Pick::default()
                }))]),
                ..effect("e1", "Purge", Kind::Activation)
            }],
        ),
        // Send 1 Example monster from the Deck to the GY, then gain 100 LP: the send is no longer last.
        with(
            MILL,
            "Example Mill",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: vec![
                    Step::new(
                        Op::Send(picked(pick_from(vec![you(Area::Deck)], all(vec![example(), monster_kind()])))),
                        Join::And,
                    ),
                    Step::new(lp(Rel::You, 100), Join::Then),
                ],
                ..effect("e1", "Mill", Kind::Activation)
            }],
        ),
        // The same, at the same time: the send stays last.
        with(
            SIEVE,
            "Example Sieve",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: vec![
                    Step::new(
                        Op::Send(picked(pick_from(vec![you(Area::Deck)], all(vec![example(), monster_kind()])))),
                        Join::And,
                    ),
                    Step::new(lp(Rel::You, 100), Join::And),
                ],
                ..effect("e1", "Sieve", Kind::Activation)
            }],
        ),
        // Cost: discard 1 monster; draw 1.
        with(
            OFFERING,
            "Example Offering",
            None,
            vec![Effect {
                from: spell_or_hand(),
                cost: steps(vec![Op::Discard(picked(pick_from(vec![you(Area::Hand)], monster_kind())))]),
                does: steps(vec![draw()]),
                ..effect("e1", "Offer", Kind::Activation)
            }],
        ),
        // From the hand, when the opponent activates an effect that adds from the Deck: discard this card; negate it.
        with(
            WARD,
            "Example Ward",
            None,
            vec![Effect {
                from: from(&[Where::Hand]),
                opt: Some(Opt::by_name()),
                respond: Some(Respond { seat: Rel::Them, about: None, includes: vec![Includes::Search] }),
                cost: steps(vec![Op::Discard(picked(Pick::of_ref(Pick::SELF)))]),
                does: steps(vec![Op::Negate(op::Negate {
                    what: NegWhat::Effect,
                    link: super::card_script::LinkRef::Answered,
                    bind: None,
                })]),
                ..effect("e1", "Ward", Kind::Quick)
            }],
        ),
        // On the opponent's turn, from the hand: discard this card, target a face-up monster they control; negate its
        // effects until the end of the turn.
        with(
            VEIL,
            "Example Veil",
            None,
            vec![Effect {
                from: from(&[Where::Hand]),
                opt: Some(Opt::by_name()),
                condition: Some(Cond::Turn(cond::Turn { whose: Rel::Them })),
                cost: steps(vec![Op::Discard(picked(Pick::of_ref(Pick::SELF)))]),
                targets: vec![Pick {
                    bind: Some(Word::Known("t")),
                    ..pick_from(vec![them(Area::Monsters)], Filter::FaceUp)
                }],
                does: steps(vec![Op::NegateEffects(op::NegateEffects {
                    pick: Pick::of_ref("t"),
                    until: crate::duel::state::UNTIL_TURN.to_string(),
                })]),
                ..effect("e1", "Veil", Kind::Quick)
            }],
        ),
        // Declare an Attribute; add 1 Example monster of it from the Deck.
        with(
            OATH,
            "Example Oath",
            None,
            vec![Effect {
                from: spell_or_hand(),
                does: vec![
                    Step::new(
                        Op::Declare(op::Declare { kind: DeclareKind::Attribute, among: None, bind: Word::Known("a") }),
                        Join::And,
                    ),
                    Step::new(
                        Op::Add(picked(pick_from(
                            vec![you(Area::Deck)],
                            all(vec![
                                example(),
                                monster_kind(),
                                Filter::Declared(filter::Declared { ref_: "a".to_string() }),
                            ]),
                        ))),
                        Join::Then,
                    ),
                ],
                ..effect("e1", "Oath", Kind::Activation)
            }],
        ),
        // An Xyz: detach 1 to draw 1; attach an Example monster from your GY.
        with(
            LORD,
            "Example Lord",
            Some(rule(vec![Proc::Xyz(proc_::Xyz { n: 2, each: Filter::Any, max: None })])),
            vec![
                Effect {
                    from: from(&[Where::MonsterZone]),
                    opt: Some(Opt::PerCopy),
                    cost: steps(vec![Op::Detach(op::Detach { n: 1, from: Pick::SELF.to_string() })]),
                    does: steps(vec![draw()]),
                    ..effect("e1", "Study", Kind::Ignition)
                },
                Effect {
                    from: from(&[Where::MonsterZone]),
                    opt: Some(Opt::PerCopy),
                    does: steps(vec![Op::Attach(op::Attach {
                        pick: pick_from(vec![you(Area::Gy)], all(vec![example(), monster_kind()])),
                        to: Pick::SELF.to_string(),
                    })]),
                    ..effect("e2", "Gather", Kind::Ignition)
                },
            ],
        ),
        // "If an Example monster is Special Summoned to your field: you can Special Summon this card from your hand."
        with(
            BEACON,
            "Example Beacon",
            None,
            vec![Effect {
                from: from(&[Where::Hand]),
                opt: Some(Opt::by_name()),
                trigger: Some(Trigger {
                    self_: false,
                    about: Some(all(vec![
                        example(),
                        monster_kind(),
                        Filter::Controller(filter::Controller { rel: Rel::You }),
                    ])),
                    timing: Timing::If,
                    ..trigger(on(Event::SpecialSummoned))
                }),
                does: steps(vec![Op::SpecialSummon(op::SpecialSummon {
                    pick: Pick::of_ref(Pick::SELF),
                    pos: Pos::Either,
                })]),
                ..effect("e1", "Answer", Kind::Trigger)
            }],
        ),
    ]
}

/// Every reference script: the first part's, then the chain's.
#[must_use]
pub fn all_scripts() -> Vec<CardScript> {
    let mut out = scripts();
    out.extend(chain_scripts());
    out
}

/// `facts`: the reference cards' facts.
#[must_use]
pub fn facts() -> Rc<FxFacts> {
    Rc::new(FxFacts::of_cards(&cards()))
}

fn canonical(facts: &Rc<FxFacts>) -> Rc<dyn Fn(i32) -> i32> {
    let f = facts.clone();
    Rc::new(move |c| f.canonical(c))
}

/// `book`: every reference script.
#[must_use]
pub fn book(facts: &Rc<FxFacts>) -> Rc<ScriptBook> {
    Rc::new(ScriptBook::all(&all_scripts(), canonical(facts)))
}

/// `bookWith(replace)`: every reference script, each of `replace` standing in for the one of the same card, or added.
#[must_use]
pub fn book_with(facts: &Rc<FxFacts>, replace: &[CardScript]) -> Rc<ScriptBook> {
    let mut list: Vec<CardScript> =
        all_scripts().into_iter().filter(|o| !replace.iter().any(|r| r.card == o.card)).collect();
    list.extend(replace.iter().cloned());
    Rc::new(ScriptBook::all(&list, canonical(facts)))
}

/// `script(code)`: `code`'s reference script.
#[must_use]
pub fn script_of(code: i32) -> Option<CardScript> {
    all_scripts().into_iter().find(|s| s.card == code)
}

/// `Slot`: a card in a zone, `index` 0 m1 or the left EMZ, in `pos`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Slot {
    pub code: i32,
    pub index: i32,
    pub pos: CardPosition,
    pub kind: ZoneKind,
}

/// `Side`: one seat's cards for a test table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Side {
    pub hand: Vec<i32>,
    pub field: Vec<Slot>,
    pub gy: Vec<i32>,
    pub banished: Vec<i32>,
    pub deck: Vec<i32>,
    pub extra: Vec<i32>,
}

/// A table's layout: the seats, the turn, whose turn and the phase.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Layout {
    pub you: Side,
    pub them: Side,
    pub turn: i32,
    pub active: i32,
    pub phase: DuelPhase,
}

/// `full(seed)`: a full table, every kind of effect the reference scripts hold, for both seats.
///
/// # Panics
///
/// Never: the reference layout lays out.
#[must_use]
pub fn full(seed: i64) -> (DuelGame, FxTable) {
    let slot = |code, index, pos, kind| Slot { code, index, pos, kind };
    let up = CardPosition::FaceUpAtk;
    let down = CardPosition::FaceDownDef;
    let you = Side {
        hand: vec![
            SCOUT, LAMP, FLASH, CALL, RALLY, SEEDS, FUSION, RITE, ORACLE, ECHO, OFFERING, OATH, CROSSROADS, MILL,
            SIEVE, PURGE, BEACON, WARDEN,
        ],
        field: vec![
            slot(TINKER, 0, up, ZoneKind::Monster),
            slot(MANDATE, 1, up, ZoneKind::Monster),
            slot(SCOUT_ALT, 2, up, ZoneKind::Monster),
            slot(SNARE, 0, down, ZoneKind::Spell),
        ],
        gy: vec![ECHO, SCOUT],
        banished: Vec::new(),
        deck: vec![
            SCOUT, ECHO, MANDATE, EMBER, PAWN, LAMP, ECHO, TINKER, KNIGHT, PAWN, SPRITE, EMBER, BEACON, MANDATE, SCOUT,
        ],
        extra: vec![BRIDGE, ARCH, SPIDER, PALADIN, REGENT, CHIMERA, LORD],
    };
    let them = Side {
        hand: vec![WARD, FLASH, ECHO],
        field: vec![
            slot(PAWN, 0, up, ZoneKind::Monster),
            slot(EMBER, 1, up, ZoneKind::Monster),
            slot(DENIAL, 0, down, ZoneKind::Spell),
            slot(SNARE, 1, down, ZoneKind::Spell),
            slot(EDICT, 2, up, ZoneKind::Spell),
        ],
        gy: Vec::new(),
        banished: Vec::new(),
        deck: vec![PAWN, MANDATE, ECHO, PAWN, WARD],
        extra: Vec::new(),
    };
    let facts = facts();
    let book = book(&facts);
    game(&Layout { you, them, turn: 2, active: 0, phase: DuelPhase::Main1 }, &book, &facts, seed)
}

/// `table(you, them, turn, active, phase, book)`: a table laid out by the table's own moves, its state fresh.
///
/// # Panics
///
/// The layout does not lay out, where Kotlin fails.
#[must_use]
pub fn table(layout: &Layout, book: &Rc<ScriptBook>, facts: &Rc<FxFacts>) -> FxTable {
    let (header, lay) = lay_out(layout, facts);
    let start = Rc::new(DuelSetup::initial(&header));
    let state =
        rules::apply_all(&start, &lay, None).expect("a layout the physics reads").expect("the test table lays out");
    FxTable { fx: Rc::new(FxState::at(&state)), state, book: book.clone(), facts: facts.clone(), seed: 0 }
}

/// `game(you, them, turn, active, phase, book, seed)`: the same table as a duel in play, its layout committed as the
/// table's own entries behind undo, the engine's state folded from that log.
///
/// # Panics
///
/// The layout does not lay out, where Kotlin fails.
#[must_use]
pub fn game(layout: &Layout, book: &Rc<ScriptBook>, facts: &Rc<FxFacts>, seed: i64) -> (DuelGame, FxTable) {
    let (h, lay) = lay_out(layout, facts);
    let header = DuelHeader { seed, ..h };
    let start = DuelGame {
        state: Rc::new(DuelSetup::initial(&header)),
        header: header.clone(),
        entries: Vec::new(),
        cursor: 0,
        floor: 0,
    };
    let laid = start.act(&lay, None, 0, false, None, &[]).expect("a layout the physics reads");
    assert!(laid.problem.is_none(), "the test table does not lay out: {:?}", laid.problem);
    let g = DuelGame { floor: laid.game.cursor, ..laid.game };
    let fx = fx_fold::fold(&header, g.played(), book, facts, &g.state);
    let t = FxTable { state: g.state.clone(), fx: Rc::new(fx), book: book.clone(), facts: facts.clone(), seed };
    (g, t)
}

/// The deal and the table's own moves that lay `layout` out.
fn lay_out(layout: &Layout, facts: &Rc<FxFacts>) -> (DuelHeader, Vec<DuelAction>) {
    let sides = [&layout.you, &layout.them];
    let ed = |code: i32| facts.get(code).is_some_and(|c| c.extra_deck());
    let setups: Vec<SeatSetup> = sides
        .iter()
        .map(|s| {
            let mut main = s.hand.clone();
            main.extend(s.field.iter().filter(|f| !ed(f.code)).map(|f| f.code));
            main.extend(&s.gy);
            main.extend(&s.banished);
            main.extend(&s.deck);
            let mut extra: Vec<i32> = s.field.iter().filter(|f| ed(f.code)).map(|f| f.code).collect();
            extra.extend(&s.extra);
            SeatSetup { main, extra, ..SeatSetup::default() }
        })
        .collect();
    // Whoever went first, the active seat has the turn.
    let header = DuelHeader {
        seats: setups.clone(),
        hand_size: 0,
        first: (layout.active + layout.turn - 1) % 2,
        ..DuelHeader::default()
    };
    let mut lay = Vec::new();
    for _ in 0..layout.turn - 1 {
        lay.push(DuelAction::EndTurn);
    }
    let place = |uid: i32, to: Place, pos: Option<CardPosition>| {
        DuelAction::Move(action::Move { uid, to, pos, how: Some(Word::Known("place")), over: false })
    };
    for (seat, s) in sides.iter().enumerate() {
        let seat = i32::try_from(seat).expect("0 or 1");
        let base = 1 + seat * 1000;
        let mut k = 0;
        let mut next = || {
            let u = base + k;
            k += 1;
            u
        };
        for _ in &s.hand {
            lay.push(place(next(), Place::pile(seat, PileKind::Hand, None), None));
        }
        for slot in s.field.iter().filter(|f| !ed(f.code)) {
            lay.push(place(next(), Place::zone(seat, slot.kind, slot.index), Some(slot.pos)));
        }
        for _ in &s.gy {
            lay.push(place(next(), Place::pile(seat, PileKind::Gy, None), None));
        }
        for _ in &s.banished {
            lay.push(place(next(), Place::pile(seat, PileKind::Banished, None), Some(CardPosition::FaceUpAtk)));
        }
        let first = base + i32::try_from(setups[usize::try_from(seat).expect("0 or 1")].main.len()).expect("a few");
        for (e, slot) in (first..).zip(s.field.iter().filter(|f| ed(f.code))) {
            lay.push(place(e, Place::zone(seat, slot.kind, slot.index), Some(slot.pos)));
        }
    }
    lay.push(DuelAction::Phase(action::Phase { phase: layout.phase }));
    (header, lay)
}

/// `uids(t, code, seat)`: the uids of `seat`'s copies of `code`, any printing, in uid order.
#[must_use]
pub fn uids(t: &FxTable, code: i32, seat: i32) -> Vec<i32> {
    let want = t.book.canonical(code);
    let mut out: Vec<i32> =
        t.state.cards.values().filter(|c| c.owner == seat && t.book.canonical(c.code) == want).map(|c| c.uid).collect();
    out.sort_unstable();
    out
}
