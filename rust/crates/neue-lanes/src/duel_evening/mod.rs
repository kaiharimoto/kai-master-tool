//! `Evening` (`DuelEveningTest.kt`): seeded duels to their end, over decks dealt from every reference card, by the app's
//! search, by the ladder's greedy player and by a wanderer that makes any move it is offered, with any answer. A duel ends, a
//! move offered is a move made, a link is settled, and no card is lost or doubled. Then each is played again at a room's
//! table. Both apps write a line a duel, and the lines are the same.
//!
//! The lane `duel-evening` asks a few; `cargo run --release -p xtask -- duel-gate` plays a thousand.

pub mod hands;
pub mod judge;
mod room;
pub mod typed;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{DuelAction, Place};
use neue_core::duel::effects::fx_engine::{self, Chooser, Decision, FxMove, FxPlay};
use neue_core::duel::effects::fx_facts::FxFacts;
use neue_core::duel::effects::fx_fold;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::matches::ai_match::{AiMatch, Player};
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::{self, MatchSeat, MatchTable, Reaches};
use neue_core::duel::net::duel_wire;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results::Engine;
use neue_core::duel::search::deciders;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::greedy_player::GreedyPlayer;
use neue_core::duel::search::search_player::{SearchPlayer, Strength};
use neue_core::duel::search::search_version;
use neue_core::duel::search::seat_door::{Choose, CueKind, DoorPlayer, SeatDoor};
use neue_core::duel::search::seen::Seen;
use neue_core::duel::search::worlds::{self, Prior, Strategy};
use neue_core::duel::state::{DuelState, ZoneKind};
use neue_core::duel::text::notation;
use serde_json::{Value, json};

/// `SplitMix64`: the same numbers in both apps.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        usize::try_from((z >> 1) % u64::try_from(n).expect("a count")).expect("a count")
    }

    fn shuffled<T>(&mut self, mut left: Vec<T>) -> Vec<T> {
        let mut out = Vec::with_capacity(left.len());
        while !left.is_empty() {
            let i = self.below(left.len());
            out.push(left.remove(i));
        }
        out
    }

    fn one(&mut self, n: usize) -> Vec<i32> {
        vec![if n == 0 { 0 } else { int(self.below(n)) }]
    }

    /// Any answer.
    fn answer(&mut self, d: &Decision) -> Vec<i32> {
        match d {
            Decision::Cards(c) => {
                let most = c.max.min(int(c.among.len()));
                if most < c.min {
                    return deciders::first(d);
                }
                let mut out = self.shuffled((0..int(c.among.len())).collect());
                let n = c.min + int(self.below(usize::try_from(most - c.min + 1).expect("a count")));
                out.truncate(usize::try_from(n).expect("a count"));
                out
            }
            Decision::Zone { among, .. } => self.one(among.len()),
            Decision::Position { among, .. } => self.one(among.len()),
            Decision::Order { triggers, .. } => self.shuffled((0..int(triggers.len())).collect()),
            Decision::YesNo { .. } => self.one(2),
            Decision::Option { among, .. } | Decision::Declare { among, .. } => self.one(among.len()),
        }
    }
}

fn int(n: usize) -> i32 {
    i32::try_from(n).expect("a count")
}

struct Any<'a>(&'a mut Dice);

impl Choose for Any<'_> {
    fn choose(&mut self, d: &Decision, _: &[Option<i32>]) -> Vec<i32> {
        self.0.answer(d)
    }
}

/// The move that resolves the seat's own link: a pass, or the next link while a chain resolves.
fn resolves(door: &mut dyn SeatDoor) -> FxMove {
    let seat = door.seat();
    let next = table(door).is_some_and(|t| fx_engine::moves(&t, seat).iter().any(|m| matches!(m, FxMove::Resolve)));
    if next { FxMove::Resolve } else { FxMove::Pass }
}

struct Random<'a>(&'a mut Dice);

impl Chooser for Random<'_> {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        self.0.answer(d)
    }
}

struct First;

impl Chooser for First {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        deciders::first(d)
    }
}

/// Any move it is offered, any attack, any answer.
struct Wanderer(Dice);

impl DoorPlayer for Wanderer {
    fn engine(&self) -> String {
        "wanderer".to_string()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        match door.kind() {
            CueKind::Choose => {
                let line = if self.0.below(2) == 0 { "go first" } else { "go second" };
                door.ops(&[line]);
            }
            CueKind::Answer => {
                door.ops(&["accept"]);
            }
            CueKind::Resolve => {
                let m = resolves(door);
                door.engine(&m, &mut Any(&mut self.0));
            }
            CueKind::Play => self.play(door),
            _ => self.answer(door),
        }
    }
}

impl Wanderer {
    fn any(&mut self, door: &mut dyn SeatDoor, offered: &[FxMove]) {
        let m = offered[self.0.below(offered.len())].clone();
        door.engine(&m, &mut Any(&mut self.0));
    }

    fn answer(&mut self, door: &mut dyn SeatDoor) {
        let seat = door.seat();
        let offered = table(door).map(|t| fx_engine::moves(&t, seat)).unwrap_or_default();
        let offered: Vec<FxMove> = offered.into_iter().filter(|m| matches!(m, FxMove::Activate { .. })).collect();
        if !offered.is_empty() && self.0.below(3) > 0 {
            self.any(door, &offered);
        } else {
            door.ops(&["pass"]);
        }
    }

    fn play(&mut self, door: &mut dyn SeatDoor) {
        door.settle();
        let seat = door.seat();
        for _ in 0..8 {
            let Some(t) = table(door) else { return };
            let s = &t.state;
            if s.active != seat || door.waits_on_other() || !s.chain.is_empty() {
                return;
            }
            let offered: Vec<FxMove> = fx_engine::moves(&t, seat)
                .into_iter()
                .filter(|m| {
                    matches!(m, FxMove::Activate { .. } | FxMove::NormalSummon { .. } | FxMove::Procedure { .. })
                })
                .collect();
            if matches!(s.phase, DuelPhase::Main1 | DuelPhase::Main2) && self.sets(door, s, &t.facts) {
                continue;
            }
            if s.phase == DuelPhase::Draw || s.phase == DuelPhase::Standby {
                door.ops(&["m1"]);
            } else if s.phase == DuelPhase::Battle && self.0.below(6) > 0 {
                self.attack(door, s);
            } else if !offered.is_empty() && self.0.below(7) > 0 {
                self.any(door, &offered);
            } else if s.phase == DuelPhase::Main1 && s.turn > 1 && self.0.below(4) > 0 {
                door.ops(&["bp"]);
            } else if s.phase == DuelPhase::Battle && self.0.below(2) == 0 {
                door.ops(&["m2"]);
            } else {
                door.ops(&["end"]);
                return;
            }
        }
    }

    /// A Spell or Trap of its hand Set, now and then: without one no Trap is ever used.
    fn sets(&mut self, door: &mut dyn SeatDoor, s: &DuelState, facts: &FxFacts) -> bool {
        let hand = &s.seat(door.seat()).expect("a seat").hand;
        let code = |u: i32| s.card(u).map_or(0, |c| c.code);
        let to_set = |u: i32| facts.get(code(u)).is_some_and(|f| !f.monster());
        let some: Vec<usize> = hand.iter().enumerate().filter(|(_, u)| to_set(**u)).map(|(i, _)| i).collect();
        let full = s.free_zones(door.seat(), ZoneKind::Spell).expect("a table that stands").is_empty();
        if some.is_empty() || full || self.0.below(3) > 0 {
            return false;
        }
        door.ops(&[&format!("e h{}", some[self.0.below(some.len())] + 1)]);
        true
    }

    fn attack(&mut self, door: &mut dyn SeatDoor, s: &DuelState) {
        let seat = door.seat();
        let monsters = |of: i32| -> Vec<i32> {
            let side = s.seat(of).expect("a seat");
            let theirs = |u: &i32| s.card(*u).is_some_and(|c| c.controller == of);
            side.monsters.iter().flatten().copied().chain(s.emz.iter().flatten().copied().filter(theirs)).collect()
        };
        let mut mine = monsters(seat);
        mine.retain(|u| {
            !s.attacks.iter().any(|a| a.attacker == *u) && s.card(*u).is_some_and(|c| c.face_up() && !c.defense())
        });
        if mine.is_empty() {
            let line = if self.0.below(2) == 0 { "m2" } else { "end" };
            door.ops(&[line]);
            return;
        }
        let Some(from) = notation::coord_of(s, mine[self.0.below(mine.len())], seat, 0) else { return };
        let theirs = monsters(1 - seat);
        let to = if theirs.is_empty() {
            Some("direct".to_string())
        } else {
            notation::coord_of(s, theirs[self.0.below(theirs.len())], seat, 0)
        };
        let Some(to) = to else { return };
        door.ops(&[&format!("a {from} {to}")]);
        if !door.waits_on_other() {
            door.settle();
        }
    }
}

type Heard = Rc<RefCell<Vec<String>>>;

fn hear(heard: &Heard, words: String) {
    let mut all = heard.borrow_mut();
    if !all.contains(&words) {
        all.push(words);
    }
}

/// A player watched at its door: what it is offered is tried, and what it is refused is written down.
struct Watched {
    player: Box<dyn DoorPlayer>,
    heard: Heard,
    aloud: bool,
}

impl DoorPlayer for Watched {
    fn engine(&self) -> String {
        self.player.engine()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        if let Some(t) = table(door) {
            for m in fx_engine::moves(&t, door.seat()) {
                let why = match fx_engine::play(&t, door.seat(), &m, &mut First) {
                    FxPlay::Done(_) => continue,
                    FxPlay::Refused(why) => why,
                    FxPlay::Cancelled => "cancelled".to_string(),
                };
                // The first answer may be a wrong pick of materials: a move is offered in vain when no answer makes it.
                let mut dice = Dice(1);
                if (0..400)
                    .any(|_| matches!(fx_engine::play(&t, door.seat(), &m, &mut Random(&mut dice)), FxPlay::Done(_)))
                {
                    continue;
                }
                hear(&self.heard, format!("offered {}: {why}", words(&t, &m)));
            }
        }
        self.player.cue(&mut At { door, heard: self.heard.clone(), aloud: self.aloud });
    }
}

/// Each step as it is asked, for one duel looked at closely.
fn trace(aloud: bool, door: &mut dyn SeatDoor, words: &str) {
    if aloud {
        let (seat, kind) = (door.seat(), door.kind());
        let v = door.seen();
        let s = v.view();
        eprintln!("s{seat} {kind:?} turn {} {:?} chain {} {words}", s.turn, s.phase, s.chain.len());
    }
}

struct At<'a> {
    door: &'a mut dyn SeatDoor,
    heard: Heard,
    aloud: bool,
}

impl SeatDoor for At<'_> {
    fn seat(&self) -> i32 {
        self.door.seat()
    }

    fn kind(&self) -> CueKind {
        self.door.kind()
    }

    fn kit(&self) -> &neue_core::duel::effects::goldfish::kit::GoldfishKit {
        self.door.kit()
    }

    fn waits_on_other(&self) -> bool {
        self.door.waits_on_other()
    }

    fn seen(&mut self) -> Seen {
        self.door.seen()
    }

    fn engine(&mut self, m: &FxMove, choose: &mut dyn Choose) -> Option<String> {
        let why = self.door.engine(m, choose);
        trace(self.aloud, self.door, &format!("{m:?}: {}", why.as_deref().unwrap_or("made")));
        let why = why?;
        // Refused, so the table is as it was.
        let t = table(self.door);
        hear(&self.heard, format!("made {}: {why}", t.map_or_else(|| "null".to_string(), |t| words(&t, m))));
        Some(why)
    }

    fn ops(&mut self, ops: &[&str]) -> (String, bool) {
        let r = self.door.ops(ops);
        trace(self.aloud, self.door, &format!("{ops:?}: {}", if r.1 { "refused" } else { "made" }));
        if r.1 {
            let line = r.0.lines().find(|l| l.starts_with('✗')).unwrap_or("null");
            hear(&self.heard, format!("typed {}: {line}", ops.join(", ")));
        }
        r
    }

    fn settle(&mut self) -> bool {
        self.door.settle()
    }
}

fn table(door: &mut dyn SeatDoor) -> Option<FxTable> {
    let seen = door.seen();
    let kit = door.kit();
    let w = worlds::deal(&seen, &Prior::Blank, 1, kit, worlds::HOLD_BACK).into_iter().next()?;
    let t = FxTable {
        state: w.game.state.clone(),
        fx: Rc::new(seen.fx.clone()),
        book: kit.book.clone(),
        facts: kit.facts.clone(),
        seed: seen.seed,
    };
    Some(t.current())
}

fn words(t: &FxTable, m: &FxMove) -> String {
    let card = |u: i32| format!("{u}/{}", t.state.card(u).map_or_else(|| "null".to_string(), |c| c.code.to_string()));
    match m {
        FxMove::Activate { uid, effect } => format!("{} of {}", effect.as_str(), card(*uid)),
        FxMove::NormalSummon { uid, set } => format!("{} {}", if *set { "set" } else { "summon" }, card(*uid)),
        FxMove::Procedure { uid, proc } => format!("procedure {proc} of {}", card(*uid)),
        FxMove::Phase(to) => format!("phase {}", to.serial_name()),
        FxMove::Pass => "pass".to_string(),
        FxMove::Resolve => "resolve".to_string(),
    }
}

/// All a table says but for whom it waits on, which no log keeps, in one order.
fn told(s: &DuelState) -> String {
    let mut cards: Vec<_> = s.cards.values().collect();
    cards.sort_by_key(|c| c.uid);
    let mut seen: Vec<String> = s.seen.0.iter().map(|x| format!("{x:?}")).collect();
    seen.sort();
    let mut epoch: Vec<String> = s.epoch.0.iter().map(|x| format!("{x:?}")).collect();
    epoch.sort();
    let table = (&s.seats, &s.emz, s.turn, s.active, s.phase, &s.chain, &s.arrows);
    let asked = (&s.thinking, s.conceded, s.next_uid, s.last_lock, &s.proposal, &s.locks);
    format!(
        "{cards:?} {table:?} {seen:?} {epoch:?} {asked:?} {:?} {:?} {:?} {:?}",
        s.resolved, s.attacks, s.opening, s.chance
    )
}

/// Every dealt card in one place, once.
fn lost(s: &DuelState) -> Vec<i32> {
    let mut at: BTreeMap<i32, i32> = BTreeMap::new();
    let mut put = |u: i32| *at.entry(u).or_default() += 1;
    for x in s.seats.iter() {
        [&x.hand, &x.deck, &x.extra, &x.gy, &x.banished].into_iter().flat_map(|p| p.iter()).for_each(|u| put(*u));
        x.monsters.iter().chain(x.spells.iter()).flatten().for_each(|u| put(*u));
        x.field.iter().for_each(|u| put(*u));
    }
    s.emz.iter().flatten().for_each(|u| put(*u));
    s.cards.values().flat_map(|c| c.under.iter()).for_each(|u| put(*u));
    // What lies under a card that has left the field has gone with nobody.
    let gone = s.cards.values().filter(|c| !matches!(s.place_of(c.uid), Some(Place::Zone(_))));
    gone.flat_map(|c| c.under.iter()).for_each(|u| put(*u));
    let mut out: Vec<i32> =
        s.cards.values().filter(|c| !c.token && at.get(&c.uid) != Some(&1)).map(|c| c.uid).collect();
    out.sort_unstable();
    out
}

/// The two decks of an evening's duel, dealt from every reference card.
fn decks(dice: &mut Dice, extra: &dyn Fn(i32) -> bool) -> Vec<(Vec<i32>, Vec<i32>)> {
    let all: Vec<i32> = fx_ref::cards().iter().map(|c| c.id.0).collect();
    let of = |want: bool| -> Vec<i32> {
        all.iter().filter(|c| extra(**c) == want).flat_map(|c| std::iter::repeat_n(*c, 3)).collect()
    };
    let mut deal = || {
        let mut main = dice.shuffled(of(false));
        main.truncate(40);
        let mut side = dice.shuffled(of(true));
        side.truncate(15);
        (main, side)
    };
    vec![deal(), deal()]
}

/// The seats these decks sit down at.
fn seats_of(decks: &[(Vec<i32>, Vec<i32>)]) -> Vec<MatchSeat> {
    decks
        .iter()
        .enumerate()
        .map(|(i, d)| MatchSeat {
            name: match_table::place_name(i),
            deck_name: "Example deck".to_string(),
            main: d.0.clone(),
            extra: d.1.clone(),
            ..MatchSeat::default()
        })
        .collect()
}

/// A duel played: its line, as Kotlin writes it, and what of its log breaks a rule of the game, which no Kotlin is asked for.
#[derive(Debug)]
#[allow(missing_docs)]
pub struct Played {
    pub line: String,
    pub broken: Vec<String>,
}

/// The duel of this number, in a line: its players, how it ended, its log's print, what each seat was refused, and what was
/// found of it at a room's table. Its log is written to `logs`, and each step said, for one looked at closely.
///
/// # Panics
///
/// Where the log cannot be written, or a table does not stand.
#[must_use]
pub fn played(n: i32, logs: Option<&Path>) -> Played {
    let kit = bench::kit();
    let mut dice = Dice(u64::try_from(i64::from(n) * 1_000_003).expect("a seed"));
    let facts = kit.facts.clone();
    let decks = decks(&mut dice, &|c| facts.get(c).is_some_and(|f| f.extra_deck()));
    let place = usize::try_from(n).expect("a seed");
    let names = ["SG", "GS", "SS", "WW", "WS", "SW", "WG", "WW"][place % 8];
    let heard: Heard = Rc::default();
    let field: Vec<Strategy> = decks.iter().map(|d| Strategy { share: 0.5, lists: vec![d.0.clone()] }).collect();
    let mut players = Vec::new();
    for k in names.chars() {
        let field = field.clone();
        let p: Box<dyn DoorPlayer> = match k {
            'S' => Box::new(SearchPlayer::new(
                Rc::new(move |_| Prior::Field(field.clone())),
                Strength::Fast,
                Rc::new(|| false),
                search_version::v0(),
                Box::new(|_, _| {}),
            )),
            'G' => Box::new(GreedyPlayer),
            _ => Box::new(Wanderer(Dice(u64::try_from(dice.below(1_000_000)).expect("a seed")))),
        };
        players.push(Player::Door(Box::new(Watched { player: p, heard: heard.clone(), aloud: logs.is_some() })));
    }
    let seats = seats_of(&decks);
    let windows = [duel_wire::ACTIVATIONS, duel_wire::FULL, duel_wire::SUMMONS][place / 8 % 3];
    let rules = MatchRules {
        turn_cap: 120,
        cue_millis: 24 * 60 * 60 * 1000,
        pace_ms: 0,
        max_cues: 20_000,
        windows: windows.to_string(),
        ..MatchRules::default()
    };
    let header = match_table::header(&format!("evening-{n}"), i64::from(n) * 7_919, &seats, 0);
    let game = DuelGame::start(&header, 0).expect("a duel dealt");
    let mut table = MatchTable::new(game, Rc::new(kit.catalog.clone()), rules, Reaches::default());
    let watching = heard.clone();
    table.on_move = Box::new(move |g| {
        let gone = lost(&g.state);
        if !gone.is_empty() {
            hear(&watching, format!("lost {gone:?}"));
        }
    });
    let mut run = AiMatch::new(
        table,
        players,
        vec![Engine::default(), Engine::default()],
        Rc::new(RefCell::new(|_: &str| {})),
        Some(kit),
    );
    let end = match run.run() {
        Ok(end) => end.expect("nobody stops it"),
        Err(why) => return Played { line: format!("{n}|{names}|threw {}| ", why.what), broken: Vec::new() },
    };
    let g = &run.table.game;
    for e in g.played() {
        let DuelAction::Note(note) = &e.action else { continue };
        let t = note.text.as_str();
        let said = ["did not", "could not", "failed", "made no move", "stopped", "cues"].iter().any(|w| t.contains(w));
        if said && e.by.as_ref().is_some_and(|b| b.by == Provenance::TABLE) {
            hear(&heard, format!("table: {t}"));
        }
    }
    // A cost can take a player's last life points, and the duel is over with the chain as it stands.
    if !g.state.chain.is_empty() && g.state.seats.iter().all(|s| s.lp > 0) {
        hear(&heard, format!("a chain of {} left standing", g.state.chain.len()));
    }
    let record = g.record("", None, None, 0);
    let again = DuelCodec::encode(&record).ok().and_then(|t| DuelCodec::decode(&t)).and_then(|r| DuelGame::of(&r).ok());
    if again.as_ref().is_none_or(|a| told(&a.state) != told(&g.state)) {
        hear(&heard, "the log tells another duel".to_string());
    }
    let kit = bench::kit();
    let engine = |of: &DuelGame| fx_fold::fold(&of.header, of.played(), &kit.book, &kit.facts, &of.state);
    if again.is_none_or(|a| engine(&a) != engine(g)) {
        hear(&heard, "the log tells another engine".to_string());
    }
    let mut broken = judge::judged(&record, g.floor, &kit);
    if let (Some(to), Ok(text)) = (logs, DuelCodec::encode(&record)) {
        std::fs::write(to.join(format!("{n}.json")), text).expect("written");
    }
    let (rooms, other) = room::again(&record, &*run.table.catalog, u64::from(n.unsigned_abs()), &heard);
    broken.extend(other);
    let r = end.result;
    let winner = r.as_ref().and_then(|r| r.winner).map_or_else(|| "null".to_string(), |w| w.to_string());
    let how = r.as_ref().map_or("null", |r| r.how.as_str());
    let faults = heard.borrow().join(";; ");
    let (turn, cues, print) = (g.state.turn, run.memo.cues, DuelCodec::print(&record));
    let line = format!("{n}|{names}|{windows} {winner} {how} {turn} {cues} {} {print} {rooms}| {faults}", g.cursor);
    Played { line, broken }
}

fn number(input: &Value) -> i32 {
    let n = input.get("duel").and_then(Value::as_i64).expect("its number");
    i32::try_from(n.rem_euclid(100_000)).expect("a small number")
}

/// `duel-evening`: a duel's line.
pub fn duel_evening(input: &Value) -> Value {
    json!(played(number(input), None).line)
}

/// `duel-hands`: a table played by hand, and a match of three.
pub fn duel_hands(input: &Value) -> Value {
    json!(hands::line(number(input)))
}
