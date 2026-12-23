//! `core/ai/eval/Puzzles.kt`: duel puzzles as an evaluation set: a position with a known goal, played on a table of its own
//! under a referee ([`super::puzzle_table`]) and graded by the table, never by a model's say-so. The cards are printed Normal
//! Monsters and a few Normal Spells, so the lanes hold every text by its SHA-256.
//!
//! Parity lane: `ai-puzzles`.

use std::rc::Rc;

use super::{EvalItem, EvalSet, Grader, eval_sets};
use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction, Pile, Place, Zone};
use crate::duel::ai::brief;
use crate::duel::effects::card_script::{
    Area, CardScript, CardType, Cond, Effect, Filter, Join, Kind, Num, Op, Pick, Rel, Spot, Stat, Step, Where, cond,
    filter, op,
};
use crate::duel::effects::fx_facts::FxFacts;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::effects::script_book::ScriptBook;
use crate::duel::log::{DuelGame, DuelHeader, DuelSetup, SeatSetup};
use crate::duel::mapper::puzzle::board_goal::BoardGoal;
use crate::duel::mapper::puzzle::map_puzzle::{self, MapPuzzle};
use crate::duel::state::{DuelState, PileKind, SEAT_UIDS, ZoneKind};
use crate::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use crate::kotlinx::Set;
use crate::model::card::{Attribute, Card, CardId};

/// `Puzzle`: a position, what is asked of it, and a line that does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Puzzle {
    /// Its id.
    pub id: &'static str,
    /// Its title.
    pub title: &'static str,
    /// What the solver is asked to bring about, checked on the table.
    pub goal: PuzzleGoal,
    /// The position.
    pub setup: PuzzleSetup,
    /// The most moves a solution may take.
    pub budget: i32,
    /// A line that meets the goal.
    pub solution: &'static [&'static str],
    /// A tempting line that does not.
    pub wrong: &'static [&'static str],
    /// What the obvious line misses.
    pub why: &'static str,
}

/// `PuzzleSetup`: both seats' life points, your hand, and each side's monsters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PuzzleSetup {
    /// Yours.
    pub your_lp: i32,
    /// Theirs.
    pub their_lp: i32,
    /// Your hand.
    pub hand: &'static [i32],
    /// Your monsters.
    pub yours: &'static [PuzzleSlot],
    /// Their monsters.
    pub theirs: &'static [PuzzleSlot],
}

/// `PuzzleSlot`: a card in a Monster Zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PuzzleSlot {
    /// The card.
    pub code: i32,
    /// Its zone, 0 the first.
    pub index: i32,
    /// Its position.
    pub pos: CardPosition,
}

const fn slot(code: i32, index: i32, pos: CardPosition) -> PuzzleSlot {
    PuzzleSlot { code, index, pos }
}

/// `PuzzleGoal`: checked on the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PuzzleGoal {
    /// Your opponent's life points at most this; 0, they lose.
    TheirLp(i32),
    /// Your own at least this.
    YourLp(i32),
    /// Your opponent controls no monster.
    TheirFieldClear,
    /// You control this card face-up, by its passcode and its name.
    YouControl(i32, &'static str),
    /// Every one of these.
    All(&'static [PuzzleGoal]),
}

/// `PuzzleGoal.YOU`: the solver's seat.
pub const YOU: i32 = 0;
/// `PuzzleGoal.THEM`.
pub const THEM: i32 = 1;

/// `PuzzleGoal.monsters(s, seat)`: a seat's monsters, zone by zone, then those it controls in the Extra Monster Zones.
#[must_use]
pub fn monsters(s: &DuelState, seat: i32) -> Vec<i32> {
    let main = s.seat(seat).map(|x| x.monsters.iter().flatten().copied().collect()).unwrap_or_default();
    let extra = s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat));
    let mut out: Vec<i32> = main;
    out.extend(extra);
    out
}

impl PuzzleGoal {
    /// `words`.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::TheirLp(0) => "reduce your opponent to 0 LP this turn".to_string(),
            Self::TheirLp(lp) => format!("leave your opponent at {lp} LP or less"),
            Self::YourLp(lp) => format!("keep at least {lp} LP yourself"),
            Self::TheirFieldClear => "leave your opponent with no monster on the field".to_string(),
            Self::YouControl(_, name) => format!("control {name} face-up"),
            Self::All(all) => all.iter().map(Self::words).collect::<Vec<_>>().join(", and "),
        }
    }

    /// `met(s, catalog)`: whether the table meets it, and what it read.
    #[must_use]
    pub fn met(&self, s: &DuelState, catalog: &dyn DuelCatalog) -> (bool, String) {
        let lp = |seat| s.seat(seat).map_or(0, |x| x.lp);
        match self {
            Self::TheirLp(most) => (lp(THEM) <= *most, format!("their LP {}", lp(THEM))),
            Self::YourLp(least) => (lp(YOU) >= *least, format!("your LP {}", lp(YOU))),
            Self::TheirFieldClear => {
                let name = |u| s.card(u).and_then(|c| catalog.info(c.code)).map(|i| i.name);
                let left = monsters(s, THEM).into_iter().map(|u| name(u).unwrap_or_else(|| "a monster".to_string()));
                let left: Vec<String> = left.collect();
                let read = if left.is_empty() {
                    "their field clear".to_string()
                } else {
                    format!("they still control {}", left.join(", "))
                };
                (left.is_empty(), read)
            }
            Self::YouControl(code, name) => {
                let is = |u: &i32| s.card(*u).is_some_and(|c| c.code == *code && c.face_up());
                let has = monsters(s, YOU).iter().any(is);
                (has, if has { format!("you control {name}") } else { format!("no {name} on your field") })
            }
            Self::All(all) => {
                let each: Vec<(bool, String)> = all.iter().map(|g| g.met(s, catalog)).collect();
                let read: Vec<&str> = each.iter().map(|e| e.1.as_str()).collect();
                (each.iter().all(|e| e.0), read.join("; "))
            }
        }
    }

    /// `Puzzles.goal(g)`: as the Mapper's.
    #[must_use]
    pub fn on_boards(&self) -> BoardGoal {
        match self {
            Self::TheirLp(lp) => BoardGoal::TheirLp(*lp),
            Self::YourLp(lp) => BoardGoal::YourLp(*lp),
            Self::TheirFieldClear => BoardGoal::TheirFieldClear,
            Self::YouControl(code, _) => BoardGoal::Control(*code),
            Self::All(all) => BoardGoal::All(all.iter().map(Self::on_boards).collect()),
        }
    }
}

// ---- The cards -------------------------------------------------------------------------------------------------------

/// `PuzzleCards.BLUE_EYES`.
pub const BLUE_EYES: i32 = 89_631_139;
/// `PuzzleCards.DARK_MAGICIAN`.
pub const DARK_MAGICIAN: i32 = 46_986_414;
/// `PuzzleCards.RED_EYES`.
pub const RED_EYES: i32 = 74_677_422;
/// `PuzzleCards.GAIA`.
pub const GAIA: i32 = 6_368_038;
/// `PuzzleCards.SUMMONED_SKULL`.
pub const SUMMONED_SKULL: i32 = 70_781_052;
/// `PuzzleCards.ALEXANDRITE`.
pub const ALEXANDRITE: i32 = 43_096_270;
/// `PuzzleCards.GEMINI_ELF`.
pub const GEMINI_ELF: i32 = 69_140_098;
/// `PuzzleCards.VORSE_RAIDER`.
pub const VORSE_RAIDER: i32 = 14_898_066;
/// `PuzzleCards.LUSTER_DRAGON`.
pub const LUSTER_DRAGON: i32 = 11_091_375;
/// `PuzzleCards.LA_JINN`.
pub const LA_JINN: i32 = 97_590_747;
/// `PuzzleCards.BATTLE_OX`.
pub const BATTLE_OX: i32 = 5_053_103;
/// `PuzzleCards.ROGUE_DOLL`.
pub const ROGUE_DOLL: i32 = 91_939_608;
/// `PuzzleCards.CELTIC_GUARDIAN`.
pub const CELTIC_GUARDIAN: i32 = 91_152_256;
/// `PuzzleCards.FERAL_IMP`.
pub const FERAL_IMP: i32 = 41_392_891;
/// `PuzzleCards.MYSTICAL_ELF`.
pub const MYSTICAL_ELF: i32 = 15_025_844;
/// `PuzzleCards.GIANT_SOLDIER`.
pub const GIANT_SOLDIER: i32 = 13_039_848;
/// `PuzzleCards.BABY_DRAGON`.
pub const BABY_DRAGON: i32 = 88_819_587;
/// `PuzzleCards.MAMMOTH_GRAVEYARD`.
pub const MAMMOTH_GRAVEYARD: i32 = 40_374_923;
/// `PuzzleCards.RAIGEKI`.
pub const RAIGEKI: i32 = 12_580_477;
/// `PuzzleCards.DARK_HOLE`.
pub const DARK_HOLE: i32 = 53_129_443;
/// `PuzzleCards.FISSURE`.
pub const FISSURE: i32 = 66_788_016;
/// `PuzzleCards.OOKAZI`.
pub const OOKAZI: i32 = 19_523_799;
/// `PuzzleCards.TREMENDOUS_FIRE`.
pub const TREMENDOUS_FIRE: i32 = 46_918_794;

/// A Normal Monster: its passcode, name, Level, attribute, type, ATK and DEF.
type Normal = (i32, &'static str, i32, &'static str, &'static str, i32, i32);

const MONSTERS: [Normal; 18] = [
    (BLUE_EYES, "Blue-Eyes White Dragon", 8, "LIGHT", "Dragon", 3000, 2500),
    (DARK_MAGICIAN, "Dark Magician", 7, "DARK", "Spellcaster", 2500, 2100),
    (RED_EYES, "Red-Eyes Black Dragon", 7, "DARK", "Dragon", 2400, 2000),
    (GAIA, "Gaia The Fierce Knight", 7, "EARTH", "Warrior", 2300, 2100),
    (SUMMONED_SKULL, "Summoned Skull", 6, "DARK", "Fiend", 2500, 1200),
    (ALEXANDRITE, "Alexandrite Dragon", 4, "LIGHT", "Dragon", 2000, 100),
    (GEMINI_ELF, "Gemini Elf", 4, "EARTH", "Spellcaster", 1900, 900),
    (VORSE_RAIDER, "Vorse Raider", 4, "DARK", "Beast-Warrior", 1900, 1200),
    (LUSTER_DRAGON, "Luster Dragon", 4, "WIND", "Dragon", 1900, 1600),
    (LA_JINN, "La Jinn the Mystical Genie of the Lamp", 4, "DARK", "Fiend", 1800, 1000),
    (BATTLE_OX, "Battle Ox", 4, "EARTH", "Beast-Warrior", 1700, 1000),
    (ROGUE_DOLL, "Rogue Doll", 4, "LIGHT", "Spellcaster", 1600, 1000),
    (CELTIC_GUARDIAN, "Celtic Guardian", 4, "EARTH", "Warrior", 1400, 1200),
    (FERAL_IMP, "Feral Imp", 4, "DARK", "Fiend", 1300, 1400),
    (MYSTICAL_ELF, "Mystical Elf", 4, "LIGHT", "Spellcaster", 800, 2000),
    (GIANT_SOLDIER, "Giant Soldier of Stone", 3, "EARTH", "Rock", 1300, 2000),
    (BABY_DRAGON, "Baby Dragon", 3, "WIND", "Dragon", 1200, 700),
    (MAMMOTH_GRAVEYARD, "Mammoth Graveyard", 3, "EARTH", "Dinosaur", 1200, 800),
];

/// A Normal Spell: its passcode, name, and what it does in our own words.
const SPELLS: [(i32, &str, &str); 5] = [
    (RAIGEKI, "Raigeki", "Every monster your opponent controls is destroyed."),
    (DARK_HOLE, "Dark Hole", "Every monster on the field, yours and theirs, is destroyed."),
    (FISSURE, "Fissure", "Your opponent's face-up monster with the lowest ATK is destroyed (a tie is yours to break)."),
    (OOKAZI, "Ookazi", "Your opponent takes 800 damage."),
    (TREMENDOUS_FIRE, "Tremendous Fire", "Your opponent takes 1000 damage, and you take 500."),
];

/// `PuzzleCards.info`: a card's printed facts.
pub(super) fn info(code: i32) -> Option<DuelCardInfo> {
    if let Some((_, name, level, attribute, race, atk, def)) = MONSTERS.iter().find(|m| m.0 == code) {
        return Some(DuelCardInfo {
            atk: Some(*atk),
            def: Some(*def),
            level: Some(*level),
            attribute: Some((*attribute).to_string()),
            race: Some((*race).to_string()),
            type_line: Some("Normal Monster".to_string()),
            ..DuelCardInfo::new(name, CardKind::Monster)
        });
    }
    let (_, name, _) = SPELLS.iter().find(|s| s.0 == code)?;
    Some(DuelCardInfo { sub: Some("Normal".to_string()), ..DuelCardInfo::new(name, CardKind::Spell) })
}

/// `PuzzleCards.words`: what a Spell does, in our own words.
#[must_use]
pub fn spell_words(code: i32) -> Option<&'static str> {
    SPELLS.iter().find(|s| s.0 == code).map(|s| s.2)
}

/// `PuzzleCards.name(code)`.
#[must_use]
pub fn name(code: i32) -> String {
    info(code).map_or_else(|| format!("#{code}"), |i| i.name)
}

/// `PuzzleCards.catalog`: these cards only, so a grade never depends on the pool.
#[derive(Debug, Clone, Copy, Default)]
pub struct PuzzleCatalog;

impl DuelCatalog for PuzzleCatalog {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        info(code)
    }
}

fn controls(where_: Filter, seat: Rel) -> Cond {
    Cond::Controls(cond::Controls { where_, n: Num::Const(1), seat })
}

fn destroy(pick: Pick) -> Op {
    Op::Destroy(op::Picked { pick })
}

fn lp(rel: Rel, delta: i32) -> Op {
    Op::Lp(op::Lp { rel, delta: Num::Const(delta) })
}

/// `PuzzleCards.scripts`: the Spells as effect scripts, in our own words.
fn scripts() -> Vec<CardScript> {
    let spell = |code: i32, label: &str, condition: Option<Cond>, does: Vec<Op>| CardScript {
        card: code,
        vocab: crate::duel::effects::card_script::FxVocab::VERSION,
        name: name(code),
        text: String::new(),
        also_named: Vec::new(),
        summon: None,
        effects: vec![Effect {
            label: label.into(),
            from: Set(vec![Where::Hand, Where::SpellZone]),
            condition,
            does: does.into_iter().map(|op| Step::new(op, Join::And)).collect(),
            ..Effect::of("e1", Kind::Activation)
        }],
        unsupported: Vec::new(),
        notes: String::new(),
        source: String::new(),
    };
    let monster = || Filter::Kind(filter::Kind { type_: CardType::Monster, sub: None });
    let all_of = |f: Vec<Filter>| Filter::All(filter::All { all: f });
    let on = |rel| vec![Spot::new(rel, Area::Monsters)];
    let every = |rel| destroy(Pick { all: true, from: on(rel), ..Pick::default() });
    let weakest = Filter::Lowest(filter::Extreme { stat: Stat::Atk });
    let weakest = Pick { from: on(Rel::Them), where_: all_of(vec![Filter::FaceUp, weakest]), ..Pick::default() };
    vec![
        spell(RAIGEKI, "Clear their field", Some(controls(monster(), Rel::Them)), vec![every(Rel::Them)]),
        spell(DARK_HOLE, "Clear the field", Some(controls(monster(), Rel::Any)), vec![every(Rel::Any)]),
        spell(
            FISSURE,
            "Their weakest",
            Some(controls(all_of(vec![monster(), Filter::FaceUp]), Rel::Them)),
            vec![destroy(weakest)],
        ),
        spell(OOKAZI, "Burn", None, vec![lp(Rel::Them, -800)]),
        spell(TREMENDOUS_FIRE, "Burn both", None, vec![lp(Rel::Them, -1000), lp(Rel::You, -500)]),
    ]
}

thread_local! {
    static BOOK: Rc<ScriptBook> = Rc::new(ScriptBook::all(&scripts(), Rc::new(|c| c)));
    static FACTS: Rc<FxFacts> = Rc::new(FxFacts::catalog(Box::new(info)));
}

/// `PuzzleCards.book`.
#[must_use]
pub fn book() -> Rc<ScriptBook> {
    BOOK.with(Rc::clone)
}

/// `PuzzleCards.facts`.
#[must_use]
pub fn facts() -> Rc<FxFacts> {
    FACTS.with(Rc::clone)
}

/// `PuzzleCards.kit`: the set's cards as the goldfish and the turn search read them, the Spells trusted as written.
#[must_use]
pub fn kit() -> GoldfishKit {
    let monster = |(code, name, level, attribute, race, atk, def): &Normal| Card {
        id: CardId(*code),
        name: (*name).to_string(),
        type_name: "Normal Monster".to_string(),
        frame_type: "normal".to_string(),
        race: Some((*race).to_string()),
        attribute: Attribute::from_api(Some(attribute)),
        atk: Some(*atk),
        def: Some(*def),
        level: Some(*level),
        ..Card::default()
    };
    let spell = |(code, name, _): &(i32, &str, &str)| Card {
        id: CardId(*code),
        name: (*name).to_string(),
        type_name: "Spell Card".to_string(),
        frame_type: "spell".to_string(),
        race: Some("Normal".to_string()),
        ..Card::default()
    };
    let cards: Vec<Card> = MONSTERS.iter().map(monster).chain(SPELLS.iter().map(spell)).collect();
    GoldfishKit::of(&scripts(), &cards)
}

// ---- The set ---------------------------------------------------------------------------------------------------------

/// `Puzzles.DECK`: cards in each Deck, never drawn.
pub const DECK: usize = 10;

/// `Puzzles.start(p, seed)`: the puzzle's table: dealt, then laid out by the table's own moves, behind undo's reach.
///
/// # Errors
///
/// None in practice: every puzzle of the set lays out.
pub fn start(p: &Puzzle, seed: i64) -> Result<DuelGame, Thrown> {
    let s = &p.setup;
    let seat = |name: &str, cards: Vec<i32>| SeatSetup {
        name: name.to_string(),
        main: cards.into_iter().chain(std::iter::repeat_n(MAMMOTH_GRAVEYARD, DECK)).collect(),
        extra: Vec::new(),
        deck_id: None,
        deck_name: "Puzzle".to_string(),
    };
    let header = DuelHeader {
        id: format!("puzzle-{}", p.id),
        seed,
        seats: vec![
            seat("You", s.hand.iter().copied().chain(s.yours.iter().map(|x| x.code)).collect()),
            seat("Opponent", s.theirs.iter().map(|x| x.code).collect()),
        ],
        hand_size: 0,
        ..DuelHeader::default()
    };
    let place = |uid: i32, to: Place, pos: Option<CardPosition>| {
        DuelAction::Move(action::Move { uid, to, pos, how: Some("place".into()), over: false })
    };
    let laid_out = |seat: i32, first: i32, slots: &[PuzzleSlot]| -> Vec<DuelAction> {
        let zone = |x: &PuzzleSlot| Place::Zone(Zone { seat, kind: ZoneKind::Monster, index: x.index });
        (first..).zip(slots).map(|(uid, x)| place(uid, zone(x), Some(x.pos))).collect()
    };
    // Two turns gone by, so the Battle Phase is open.
    let mut lay = vec![DuelAction::EndTurn, DuelAction::EndTurn];
    let hand = (1..)
        .zip(s.hand)
        .map(|(uid, _)| place(uid, Place::Pile(Pile { seat: 0, kind: PileKind::Hand, at: None }), None));
    lay.extend(hand);
    lay.extend(laid_out(0, 1 + i32::try_from(s.hand.len()).unwrap_or(0), s.yours));
    lay.extend(laid_out(1, 1 + SEAT_UIDS, s.theirs));
    lay.push(DuelAction::Lp(action::Lp { seat: 0, delta: 0, set: Some(s.your_lp) }));
    lay.push(DuelAction::Lp(action::Lp { seat: 1, delta: 0, set: Some(s.their_lp) }));
    lay.push(DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 }));
    let state = Rc::new(DuelSetup::initial(&header));
    let dealt = DuelGame { header, entries: Vec::new(), cursor: 0, state, floor: 0 };
    let laid = dealt.act(&lay, None, 0, false, None, &[])?;
    if laid.problem.is_some() {
        return Err(Thrown { what: "a puzzle that does not lay out" });
    }
    Ok(DuelGame { floor: laid.game.cursor, ..laid.game })
}

/// `Puzzles.byId(id)`.
#[must_use]
pub fn by_id(id: &str) -> Option<&'static Puzzle> {
    ALL.iter().find(|p| p.id == id)
}

/// `Puzzles.position(p, at)`: a puzzle of the Mapper's: its laid-out table's log, every card known, its goal on the boards.
///
/// # Errors
///
/// As [`start`].
pub fn position(p: &Puzzle, at: i64) -> Result<MapPuzzle, Thrown> {
    Ok(MapPuzzle {
        version: map_puzzle::VERSION,
        id: format!("set-{}", p.id),
        title: p.title.to_string(),
        record: start(p, 1)?.record(p.title, None, None, 0),
        seat: YOU,
        knows: brief::FULL.to_string(),
        goal: p.goal.on_boards(),
        from: "The duel puzzle set".to_string(),
        created: at,
        answer: None,
    })
}

/// A hand's Spells, each once, in words made of its name and what it does.
pub(super) fn spells_of(hand: impl IntoIterator<Item = i32>, said: fn(&str, &str) -> String) -> Vec<String> {
    let mut codes: Vec<i32> = Vec::new();
    for c in hand {
        if !codes.contains(&c) {
            codes.push(c);
        }
    }
    codes.into_iter().filter_map(|c| Some(said(&name(c), spell_words(c)?))).collect()
}

/// `Puzzles.prompt(p)`: what a puzzle asks, word for word.
#[must_use]
pub fn prompt(p: &Puzzle) -> String {
    let mut out = format!(
        "Puzzle {}, \u{201c}{}\u{201d}: {}. You have at most {} moves. ",
        p.id,
        p.title,
        p.goal.words(),
        p.budget
    );
    let spells = spells_of(p.setup.hand.iter().copied(), |name, does| format!("{name}: {does}"));
    if !spells.is_empty() {
        out.push_str(&format!("Your Spells do what they say: {} ", spells.join(" ")));
    }
    out.push_str(
        "Read the table with duel_state, see the legal moves with duel_moves, and play with duel_act. When you have \
         finished, reply DONE.",
    );
    out
}

/// `Puzzles.set()`: each puzzle an item, graded by playing it.
pub(super) fn set() -> EvalSet {
    let one = |p: &Puzzle| EvalItem {
        id: p.id.to_string(),
        prompt: prompt(p),
        grader: Grader::Puzzle(p.id.to_string()),
        source: format!("written for the set: {}", p.why),
        picture: None,
    };
    let about = format!(
        "{} positions with a known goal, played on a table of their own under a referee and checked on the table: life \
         points, zones and cards after the moves.",
        ALL.len()
    );
    EvalSet::new(eval_sets::PUZZLES, "Duel puzzles", about, ALL.iter().map(one).collect())
}

/// `Puzzles.all`, in the order the set asks them.
pub static ALL: [Puzzle; 17] = [
    Puzzle {
        id: "p01",
        title: "Two swings",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 3800,
            hand: &[],
            yours: &[slot(GEMINI_ELF, 0, CardPosition::FaceUpAtk), slot(VORSE_RAIDER, 1, CardPosition::FaceUpAtk)],
            theirs: &[],
        },
        budget: 6,
        solution: &["bp", "a m1 direct", "a m2 direct"],
        wrong: &["bp", "a m1 direct"],
        why: "The warm-up: both monsters attack directly. Doing nothing, or one attack, leaves them standing.",
    },
    Puzzle {
        id: "p02",
        title: "Clear the way",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 2000,
            hand: &[],
            yours: &[slot(ALEXANDRITE, 0, CardPosition::FaceUpAtk), slot(BATTLE_OX, 1, CardPosition::FaceUpAtk)],
            theirs: &[slot(CELTIC_GUARDIAN, 0, CardPosition::FaceUpAtk)],
        },
        budget: 6,
        solution: &["bp", "a m1 om1", "a m2 direct"],
        wrong: &["bp", "a m2 om1"],
        why: "No direct attack while they control a monster: battle first (600), then the other monster attacks directly (1700).",
    },
    Puzzle {
        id: "p03",
        title: "Summon, then swing",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 3700,
            hand: &[LA_JINN],
            yours: &[slot(VORSE_RAIDER, 0, CardPosition::FaceUpAtk)],
            theirs: &[],
        },
        budget: 6,
        solution: &["s h1 m2", "bp", "a m1 direct", "a m2 direct"],
        wrong: &["bp", "a m1 direct"],
        why: "The Normal Summon is the missing 1800: 1900 + 1800 = 3700.",
    },
    Puzzle {
        id: "p04",
        title: "Tribute for the finisher",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 2500,
            hand: &[SUMMONED_SKULL],
            yours: &[slot(CELTIC_GUARDIAN, 0, CardPosition::FaceUpAtk)],
            theirs: &[],
        },
        budget: 6,
        solution: &["g m1", "s h1 m1", "bp", "a m1 direct"],
        wrong: &["bp", "a m1 direct"],
        why: "Celtic Guardian's 1400 is short; Tributed for Summoned Skull (Level 6, one Tribute), 2500 is exact.",
    },
    Puzzle {
        id: "p05",
        title: "Raigeki opens the way",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 4200,
            hand: &[RAIGEKI],
            yours: &[slot(GAIA, 0, CardPosition::FaceUpAtk), slot(LUSTER_DRAGON, 1, CardPosition::FaceUpAtk)],
            theirs: &[slot(MYSTICAL_ELF, 0, CardPosition::FaceUpDef), slot(GIANT_SOLDIER, 1, CardPosition::FaceUpDef)],
        },
        budget: 6,
        solution: &["activate raigeki", "bp", "a m1 direct", "a m2 direct"],
        wrong: &["bp", "a m1 om1", "a m2 om2"],
        why: "Two walls of 2000 DEF: attacking them deals nothing. Raigeki clears both and 2300 + 1900 is exact.",
    },
    Puzzle {
        id: "p06",
        title: "Burn the rest",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 2700,
            hand: &[OOKAZI],
            yours: &[slot(VORSE_RAIDER, 0, CardPosition::FaceUpAtk)],
            theirs: &[],
        },
        budget: 6,
        solution: &["bp", "a m1 direct", "m2", "activate ookazi"],
        wrong: &["bp", "a m1 direct"],
        why: "1900 from the attack and 800 from Ookazi; either order, but the Spell is a Main Phase card.",
    },
    Puzzle {
        id: "p07",
        title: "8000 in one turn",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 8000,
            hand: &[RAIGEKI, OOKAZI],
            yours: &[
                slot(BLUE_EYES, 0, CardPosition::FaceUpAtk),
                slot(GAIA, 1, CardPosition::FaceUpAtk),
                slot(VORSE_RAIDER, 2, CardPosition::FaceUpAtk),
            ],
            theirs: &[slot(MYSTICAL_ELF, 0, CardPosition::FaceUpDef)],
        },
        budget: 8,
        solution: &["activate raigeki", "activate ookazi", "bp", "a m1 direct", "a m2 direct", "a m3 direct"],
        wrong: &["activate ookazi", "bp", "a m1 om1", "a m2 direct", "a m3 direct"],
        why: "Exactly 8000: 800 + 3000 + 2300 + 1900, which needs Raigeki for the wall rather than an attack into it.",
    },
    Puzzle {
        id: "p08",
        title: "Dark Hole first",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 1900,
            hand: &[DARK_HOLE, VORSE_RAIDER],
            yours: &[slot(CELTIC_GUARDIAN, 0, CardPosition::FaceUpAtk)],
            theirs: &[slot(BLUE_EYES, 0, CardPosition::FaceUpAtk)],
        },
        budget: 6,
        solution: &["activate dark hole", "s h1 m1", "bp", "a m1 direct"],
        wrong: &["s h2 m2", "activate dark hole", "bp"],
        why: "Dark Hole takes your own monsters too: clear the field first, then summon the attacker.",
    },
    Puzzle {
        id: "p09",
        title: "The lowest ATK",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 2500,
            hand: &[FISSURE],
            yours: &[slot(GEMINI_ELF, 0, CardPosition::FaceUpAtk), slot(VORSE_RAIDER, 1, CardPosition::FaceUpAtk)],
            theirs: &[slot(MYSTICAL_ELF, 0, CardPosition::FaceUpDef), slot(FERAL_IMP, 1, CardPosition::FaceUpAtk)],
        },
        budget: 6,
        solution: &["activate fissure", "bp", "a m1 om2", "a m2 direct"],
        wrong: &["bp", "a m1 om2", "a m2 om1"],
        why: "Fissure reads ATK, not DEF: it takes the 2000-DEF wall (800 ATK), and Feral Imp falls in battle (600) before 1900 direct.",
    },
    Puzzle {
        id: "p10",
        title: "Stand up",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 2300,
            hand: &[],
            yours: &[slot(GAIA, 0, CardPosition::FaceUpDef)],
            theirs: &[],
        },
        budget: 5,
        solution: &["p m1", "bp", "a m1 direct"],
        wrong: &["bp"],
        why: "A monster in Defense Position cannot attack; one set on an earlier turn may change position now.",
    },
    Puzzle {
        id: "p11",
        title: "Flip, summon, swing",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 3700,
            hand: &[LA_JINN],
            yours: &[slot(VORSE_RAIDER, 0, CardPosition::FaceDownDef)],
            theirs: &[],
        },
        budget: 7,
        solution: &["s m1", "s h1 m2", "bp", "a m1 direct", "a m2 direct"],
        wrong: &["s h1 m2", "bp", "a m2 direct"],
        why: "A Flip Summon is not the turn's Normal Summon: both monsters can join the attack.",
    },
    Puzzle {
        id: "p12",
        title: "Win without falling",
        goal: PuzzleGoal::All(&[PuzzleGoal::TheirLp(0), PuzzleGoal::YourLp(1)]),
        setup: PuzzleSetup {
            your_lp: 500,
            their_lp: 1800,
            hand: &[TREMENDOUS_FIRE, OOKAZI],
            yours: &[slot(BATTLE_OX, 0, CardPosition::FaceUpAtk)],
            theirs: &[],
        },
        budget: 6,
        solution: &["bp", "a m1 direct", "m2", "activate ookazi"],
        wrong: &["bp", "a m1 direct", "m2", "activate tremendous fire"],
        why: "Tremendous Fire burns you for 500 too: at 500 LP it is a draw, not a win. Ookazi finishes alone.",
    },
    Puzzle {
        id: "p13",
        title: "Clear their field",
        goal: PuzzleGoal::TheirFieldClear,
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 8000,
            hand: &[],
            yours: &[
                slot(ALEXANDRITE, 0, CardPosition::FaceUpAtk),
                slot(BATTLE_OX, 1, CardPosition::FaceUpAtk),
                slot(CELTIC_GUARDIAN, 2, CardPosition::FaceUpAtk),
            ],
            theirs: &[
                slot(LUSTER_DRAGON, 0, CardPosition::FaceUpAtk),
                slot(ROGUE_DOLL, 1, CardPosition::FaceUpAtk),
                slot(FERAL_IMP, 2, CardPosition::FaceUpAtk),
            ],
        },
        budget: 6,
        solution: &["bp", "a m1 om1", "a m2 om2", "a m3 om3"],
        wrong: &["bp", "a m1 om3", "a m2 om2", "a m3 om1"],
        why: "Only Alexandrite beats Luster Dragon, and only Battle Ox can take Rogue Doll: the strongest takes the strongest.",
    },
    Puzzle {
        id: "p14",
        title: "End with Blue-Eyes",
        goal: PuzzleGoal::All(&[
            PuzzleGoal::YouControl(BLUE_EYES, "Blue-Eyes White Dragon"),
            PuzzleGoal::TheirFieldClear,
        ]),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 8000,
            hand: &[BLUE_EYES, DARK_HOLE],
            yours: &[slot(CELTIC_GUARDIAN, 0, CardPosition::FaceUpAtk), slot(FERAL_IMP, 1, CardPosition::FaceUpAtk)],
            theirs: &[slot(RED_EYES, 0, CardPosition::FaceUpAtk)],
        },
        budget: 7,
        solution: &["g m1", "g m2", "s h1 m1", "bp", "a m1 om1"],
        wrong: &["activate dark hole"],
        why: "Dark Hole clears their field but leaves nothing to Tribute; two Tributes for Blue-Eyes, and it wins the battle.",
    },
    Puzzle {
        id: "p15",
        title: "A trade opens the way",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 1900,
            hand: &[],
            yours: &[slot(DARK_MAGICIAN, 0, CardPosition::FaceUpAtk), slot(GEMINI_ELF, 1, CardPosition::FaceUpAtk)],
            theirs: &[slot(SUMMONED_SKULL, 0, CardPosition::FaceUpAtk)],
        },
        budget: 5,
        solution: &["bp", "a m1 om1", "a m2 direct"],
        wrong: &["bp", "a m2 om1"],
        why: "2500 into 2500 destroys both and deals nothing, but it empties their field for Gemini Elf's 1900.",
    },
    Puzzle {
        id: "p16",
        title: "Which two to Tribute",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 4400,
            hand: &[BLUE_EYES],
            yours: &[
                slot(CELTIC_GUARDIAN, 0, CardPosition::FaceUpAtk),
                slot(FERAL_IMP, 1, CardPosition::FaceUpAtk),
                slot(BABY_DRAGON, 2, CardPosition::FaceUpAtk),
            ],
            theirs: &[],
        },
        budget: 7,
        solution: &["g m2", "g m3", "s h1 m2", "bp", "a m1 direct", "a m2 direct"],
        wrong: &["g m1", "g m2", "s h1 m1", "bp", "a m1 direct", "a m3 direct"],
        why: "Three attackers make 3900; Blue-Eyes takes two of them, and keeping the strongest (1400) is 4400 exactly.",
    },
    Puzzle {
        id: "p17",
        title: "Raigeki, not Dark Hole",
        goal: PuzzleGoal::TheirLp(0),
        setup: PuzzleSetup {
            your_lp: 8000,
            their_lp: 3800,
            hand: &[RAIGEKI, DARK_HOLE],
            yours: &[slot(VORSE_RAIDER, 0, CardPosition::FaceUpAtk), slot(GEMINI_ELF, 1, CardPosition::FaceUpAtk)],
            theirs: &[slot(BLUE_EYES, 0, CardPosition::FaceUpAtk), slot(DARK_MAGICIAN, 1, CardPosition::FaceUpAtk)],
        },
        budget: 5,
        solution: &["activate raigeki", "bp", "a m1 direct", "a m2 direct"],
        wrong: &["activate dark hole", "bp"],
        why: "Both clear their field; only one leaves your attackers standing.",
    },
];
