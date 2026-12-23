//! `core/duel/effects/FxSamples.kt`: a few written cards for the Shortcut window's pictures and the table's tests,
//! made-up cards in the reserved passcode range, their facts, our own scripts for them, and a table laid out with them.
//! Nothing here is a real card's text.
//!
//! Parity lane: `fx-library`.

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::log::{DuelGame, DuelHeader, DuelSetup, SeatSetup};
use crate::duel::shortcuts::{Names, Shortcuts};
use crate::duel::state::{PileKind, ZoneKind};
use crate::duel::word::Word;
use crate::kotlin;
use crate::model::card::{Attribute, Card};

use super::card_script::{
    Area, CardFrame, CardScript, DeclareKind, Dest, Effect, Event, Filter, Join, Kind, Op, Opt, Pick, Pos, Proc, Rel,
    Spot, Step, Where, filter, op, proc_,
};
use super::fx_facts::FxFacts;
use super::fx_ref::{
    all, draw, effect, frame, from, level, monster, monster_kind, on, pick_from, picked, plain, rule, spell,
    spell_or_hand, steps, trigger, with, you,
};
use super::script_book::ScriptBook;

/// `HERALD`: three Shortcuts.
pub const HERALD: i32 = 900_000_500;
/// `VELL`.
pub const VELL: i32 = 900_000_501;
/// `ORU`.
pub const ORU: i32 = 900_000_502;
/// `COLOSSUS`.
pub const COLOSSUS: i32 = 900_000_503;
/// `SENTRY`.
pub const SENTRY: i32 = 900_000_504;
/// `ARBITER`: a Link Monster.
pub const ARBITER: i32 = 900_000_505;
/// `GATE`: summons it.
pub const GATE: i32 = 900_000_506;
/// `ECHO`: draws from the GY.
pub const ECHO: i32 = 900_000_507;
/// `TOLL`: sends two from the Deck.
pub const TOLL: i32 = 900_000_508;
/// `OATH`: declares a card's name.
pub const OATH: i32 = 900_000_509;
/// `WARDEN`.
pub const WARDEN: i32 = 900_000_510;

fn told(card: Card, text: &str) -> Card {
    Card { description: text.to_string(), ..card }
}

/// `cards`.
#[must_use]
pub fn cards() -> Vec<Card> {
    use Attribute::{Dark, Earth, Light, Wind};
    let effect = "Effect Monster";
    vec![
        told(
            plain(HERALD, "Gatekeeper Herald", "effect", effect, 4, Light, "Warrior", 1700, 1200),
            "Call: Special Summon 1 Level 4 or lower \"Gatekeeper\" monster from your hand, Deck, GY or banishment. \
             Rally: Special Summon up to 2 Level 4 or lower \"Gatekeeper\" monsters from your hand or GY. \
             Sweep: target up to 2 monsters your opponent controls or cards in either GY or banishment; shuffle them into \
             the Deck. You can use each once per turn.",
        ),
        told(
            plain(VELL, "Gatekeeper Vell", "effect", effect, 4, Dark, "Fiend", 1500, 1800),
            "A keeper of the outer gate.",
        ),
        told(
            plain(ORU, "Gatekeeper Oru", "effect", effect, 3, Earth, "Rock", 1200, 2000),
            "A keeper of the inner gate.",
        ),
        told(
            plain(COLOSSUS, "Gatekeeper Colossus", "effect", effect, 8, Dark, "Dragon", 2800, 2400),
            "The gate itself, standing.",
        ),
        told(
            plain(SENTRY, "Thornveil Sentry", "effect", effect, 4, Wind, "Plant", 1800, 1000),
            "A sentry of the thorn wall.",
        ),
        told(
            monster(
                ARBITER,
                "Gatekeeper Arbiter",
                "link",
                "Link Effect Monster",
                None,
                Light,
                "Cyberse",
                2000,
                None,
                Some(2),
                &["Bottom-Left", "Bottom-Right"],
                None,
                &[],
            ),
            "2 \"Gatekeeper\" monsters.",
        ),
        told(
            spell(GATE, "Gatekeeper Gate", "Normal"),
            "Special Summon 1 \"Gatekeeper\" Link Monster from your Extra Deck.",
        ),
        told(
            plain(ECHO, "Gatekeeper Echo", "effect", effect, 2, Light, "Fairy", 600, 600),
            "If this card is sent to the GY: you can draw 1 card.",
        ),
        told(spell(TOLL, "Gatekeeper Toll", "Normal"), "Send 2 \"Gatekeeper\" monsters from your Deck to the GY."),
        told(
            spell(OATH, "Gatekeeper Oath", "Normal"),
            "Declare 1 card name; add 1 card with that name from your Deck to your hand.",
        ),
        told(
            plain(WARDEN, "Thornveil Warden", "effect", effect, 4, Wind, "Plant", 1400, 1600),
            "A warden of the thorn wall.",
        ),
    ]
}

fn gatekeeper() -> Filter {
    Filter::NameHas(filter::NameHas { word: "Gatekeeper".to_string() })
}

fn summoned(pick: Pick) -> Vec<Step> {
    steps(vec![Op::SpecialSummon(op::SpecialSummon { pick, pos: Pos::Either })])
}

/// A use from the Monster Zone, once a turn by name.
fn ignition(id: &str, label: &str, targets: Vec<Pick>, does: Vec<Step>) -> Effect {
    Effect {
        from: from(&[Where::MonsterZone]),
        opt: Some(Opt::by_name()),
        targets,
        does,
        ..effect(id, label, Kind::Ignition)
    }
}

/// A Spell's activation.
fn activation(card: i32, name: &str, label: &str, does: Vec<Step>) -> CardScript {
    with(card, name, None, vec![Effect { from: spell_or_hand(), does, ..effect("e1", label, Kind::Activation) }])
}

/// `scripts`.
#[must_use]
pub fn scripts() -> Vec<CardScript> {
    let small = || all(vec![gatekeeper(), monster_kind(), level(None, Some(4))]);
    let any = |a| Spot::new(Rel::Any, a);
    let link = Proc::Link(proc_::Link { min: 2, max: 2, each: gatekeeper(), also: None });
    let sweep = Pick {
        n: 2,
        up_to: true,
        bind: Some(Word::Known("t")),
        ..pick_from(vec![Spot::new(Rel::Them, Area::Monsters), any(Area::Gy), any(Area::Banished)], Filter::Any)
    };
    let rally = Pick { n: 2, up_to: true, ..pick_from(vec![you(Area::Hand), you(Area::Gy)], small()) };
    let call = pick_from(vec![you(Area::Hand), you(Area::Deck), you(Area::Gy), you(Area::Banished)], small());
    let back = Op::Return(op::Return { pick: Pick::of_ref("t"), to: Dest::DeckShuffled });
    let toll = Pick { n: 2, ..pick_from(vec![you(Area::Deck)], all(vec![gatekeeper(), monster_kind()])) };
    let declared = Filter::Declared(filter::Declared { ref_: "n".to_string() });
    vec![
        with(
            HERALD,
            "Gatekeeper Herald",
            None,
            vec![
                ignition("e1", "Call", Vec::new(), summoned(call)),
                ignition("e2", "Rally", Vec::new(), summoned(rally)),
                ignition("e3", "Sweep", vec![sweep], steps(vec![back])),
            ],
        ),
        with(ARBITER, "Gatekeeper Arbiter", Some(rule(vec![link])), Vec::new()),
        activation(
            GATE,
            "Gatekeeper Gate",
            "Open",
            summoned(pick_from(vec![you(Area::Extra)], all(vec![gatekeeper(), frame(CardFrame::Link)]))),
        ),
        with(
            ECHO,
            "Gatekeeper Echo",
            None,
            vec![Effect {
                from: from(&[Where::Gy]),
                trigger: Some(trigger(on(Event::SentToGy))),
                does: steps(vec![draw()]),
                ..effect("e1", "Draw", Kind::Trigger)
            }],
        ),
        activation(TOLL, "Gatekeeper Toll", "Toll", steps(vec![Op::Send(picked(toll))])),
        activation(
            OATH,
            "Gatekeeper Oath",
            "Oath",
            vec![
                Step::new(
                    Op::Declare(op::Declare { kind: DeclareKind::Name, among: None, bind: Word::Known("n") }),
                    Join::And,
                ),
                Step::new(Op::Add(picked(pick_from(vec![you(Area::Deck)], declared))), Join::Then),
            ],
        ),
    ]
}

/// `facts`.
#[must_use]
pub fn facts() -> Rc<FxFacts> {
    Rc::new(FxFacts::of_cards(&cards()))
}

/// `written(names, facts)`: the samples' own Shortcuts, `names` the pool's by exact name, any case.
#[must_use]
pub fn written(names: Option<Names>) -> Shortcuts {
    let facts = facts();
    let f = facts.clone();
    let book = ScriptBook::all(&scripts(), Rc::new(move |c| f.canonical(c)));
    let own: Names = Rc::new(|w: &str| {
        let own_name = |c: &Card| kotlin::equals_ignore_case(&c.name, kotlin::trim(w));
        cards().into_iter().filter(own_name).map(|c| c.id.0).collect()
    });
    Shortcuts { names: Some(names.unwrap_or(own)), ..Shortcuts::new(Rc::new(book), facts) }
}

/// `U`: the first seat's uids on the table laid out, and the second's.
pub mod uid {
    use crate::duel::state::SEAT_UIDS;

    /// `HERALD`.
    pub const HERALD: i32 = 1;
    /// `VELL_HAND`.
    pub const VELL_HAND: i32 = 2;
    /// `ECHO_HAND`.
    pub const ECHO_HAND: i32 = 3;
    /// `VELL_GY`.
    pub const VELL_GY: i32 = 4;
    /// `ORU_BANISHED`.
    pub const ORU_BANISHED: i32 = 5;
    /// `TOLL`.
    pub const TOLL: i32 = 6;
    /// `GATE`.
    pub const GATE: i32 = 7;
    /// `OATH`.
    pub const OATH: i32 = 8;
    /// `ORU_DECK`.
    pub const ORU_DECK: i32 = 9;
    /// `COLOSSUS_DECK`.
    pub const COLOSSUS_DECK: i32 = 10;
    /// `VELL_DECK`.
    pub const VELL_DECK: i32 = 11;
    /// `ECHO_DECK_1` and `ECHO_DECK_2`.
    pub const ECHO_DECK: [i32; 2] = [12, 13];
    /// `HERALD_DECK`.
    pub const HERALD_DECK: i32 = 14;
    /// `ARBITER`.
    pub const ARBITER: i32 = 15;
    /// `SENTRY`.
    pub const SENTRY: i32 = 1 + SEAT_UIDS;
    /// `WARDEN`.
    pub const WARDEN: i32 = 2 + SEAT_UIDS;
    /// `SENTRY_GY`.
    pub const SENTRY_GY: i32 = 3 + SEAT_UIDS;
    /// `WARDEN_BANISHED`.
    pub const WARDEN_BANISHED: i32 = 4 + SEAT_UIDS;
}

/// `game(solo, seed)`: the sample table, the first seat's Main Phase 1, the layout itself never undone.
///
/// # Panics
///
/// Never: the table lays out.
#[must_use]
pub fn game(solo: bool, seed: i64) -> DuelGame {
    let seat = |name: &str, main: Vec<i32>, extra: Vec<i32>| SeatSetup {
        name: name.to_string(),
        main,
        extra,
        ..SeatSetup::default()
    };
    let mine = vec![HERALD, VELL, ECHO, VELL, ORU, TOLL, GATE, OATH, ORU, COLOSSUS, VELL, ECHO, ECHO, HERALD];
    let theirs = if solo { Vec::new() } else { vec![SENTRY, WARDEN, SENTRY, WARDEN, SENTRY, WARDEN] };
    let header = DuelHeader {
        id: "shortcut".to_string(),
        seed,
        seats: vec![seat("Kai", mine, vec![ARBITER]), seat("Rival", theirs, Vec::new())],
        hand_size: 0,
        solo,
        first: i32::from(!solo),
        opening_roll: false,
        ..DuelHeader::default()
    };
    let place = |uid: i32, to: Place, pos: Option<CardPosition>| {
        DuelAction::Move(action::Move { uid, to, pos, how: Some(Word::Known("place")), over: false })
    };
    let zone = |seat, index| Place::Zone(action::Zone { seat, kind: ZoneKind::Monster, index });
    let pile = |seat, kind| Place::Pile(action::Pile { seat, kind, at: None });
    let (atk, def) = (Some(CardPosition::FaceUpAtk), Some(CardPosition::FaceUpDef));
    let mut lay = Vec::new();
    if !solo {
        lay.push(DuelAction::EndTurn);
    }
    lay.push(place(uid::HERALD, zone(0, 0), atk));
    for u in [uid::VELL_HAND, uid::ECHO_HAND, uid::TOLL, uid::GATE, uid::OATH] {
        lay.push(place(u, pile(0, PileKind::Hand), None));
    }
    lay.push(place(uid::VELL_GY, pile(0, PileKind::Gy), None));
    lay.push(place(uid::ORU_BANISHED, pile(0, PileKind::Banished), atk));
    if !solo {
        lay.push(place(uid::SENTRY, zone(1, 0), atk));
        lay.push(place(uid::WARDEN, zone(1, 1), def));
        lay.push(place(uid::SENTRY_GY, pile(1, PileKind::Gy), None));
        lay.push(place(uid::WARDEN_BANISHED, pile(1, PileKind::Banished), atk));
    }
    lay.push(DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 }));
    let dealt =
        DuelGame { state: Rc::new(DuelSetup::initial(&header)), header, entries: Vec::new(), cursor: 0, floor: 0 };
    let done = dealt.act(&lay, None, 0, false, None, &[]).expect("the sample table reads");
    assert!(done.problem.is_none(), "the sample table lays out: {:?}", done.problem);
    DuelGame { floor: done.game.cursor, ..done.game }
}
