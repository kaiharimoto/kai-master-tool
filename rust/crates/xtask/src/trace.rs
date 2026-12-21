//! `cargo xtask trace-gate`: the duel's physics in `neue_core::duel` against Kotlin's engine trace.
//!
//! `EngineTraceTest` in `app/core` walks the reference table and writes each engine move with the table's hashes
//! after it (`trace.jsonl`) and what it counted (`kotlin.txt`). This command reads each move's starting table and
//! actions with the port's own reader (`DuelCodec`), plays them through the port's rules, and holds every table it
//! reaches to Kotlin's: the test's canonical text hashed, and its structural key. Then it adds what makes its green
//! mean something:
//!
//! - it replayed as many moves and actions as Kotlin wrote, and as many lines as the trace holds;
//! - no fewer than the floors, so a trace of nothing cannot pass;
//! - a trace with one hash changed is refused, so the comparison is known to compare;
//! - on every table, each card's place as the index carried from the table before answers it is the place a walk
//!   of the table finds (Kotlin's `madeFrom`; the canonical text never asks where a card is).
//!
//! It also holds the port's effects engine (`neue_core::duel::effects`, R4.2) to the moves the walks made. Each line
//! says how Kotlin's engine came to its move: the walk's seed (its first move), the seat, the move, where it stood
//! among the seat's moves and the walk's answers to the decisions it asked. On each move's starting table, the
//! port's engine names the seat, lists the seat's moves, and plays Kotlin's with Kotlin's answers: the seat must be
//! Kotlin's, the move among the port's at Kotlin's place in a list as long, and the actions Kotlin's, every answer
//! asked for. The tables are `FxRef.full(seed)`'s and the port's own after it: the engine's state carried move to
//! move, the table the physics replay reaches. Every move that is not so is counted, and one fails the gate; a copy
//! of the trace with one move's actions changed where the physics never looks must be refused by this check alone.
//!
//! After `FxRef.full`'s walks the trace walks every other reference table the `fx-moves` lane lays (R4.5). Such a
//! walk's first move carries its table's spec (`table`), and the port lays the table from it as the lane's runner does
//! ([`neue_lanes::reference_table`]), the variant scripts of the two "variants" tables too. Every table must be walked:
//! at least [`MIN_TABLES`] tables, each with at least [`MIN_TABLE_MOVES`] moves.
//!
//! `canon`, `structural` and the hash are the test's own, not the app's, so they are here and not in the port.
//! `tools/perf/duel-physics`, the prototype this gate first held, is left as `docs/perf/LANGUAGE.md` measured it.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::DuelAction;
use neue_core::duel::effects::fx_engine::{self, Chooser, Decision, FxMove, FxPlay};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_state::{FxState, FxTable};
use neue_core::duel::log::DuelCodec;
use neue_core::duel::rules::{self, Outcome};
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Typed};

use crate::args::{Args, Takes};

/// The fewest engine moves a trace may hold. The reference run is 400 seeded walks on the full table, 11,959 moves and
/// 28,638 actions, and then 100 on each of the eight other tables: 23,449 moves and 54,971 actions in all.
const MIN_MOVES: u64 = 20_000;
const MIN_ACTIONS: u64 = 47_000;

/// The fewest tables a trace walks, `FxRef.full` and the eight others `fx-moves` lays, and the fewest moves on each. The
/// reference run's smallest is the table where one event raises both seats' triggers: 438 moves in its 100 walks.
const MIN_TABLES: usize = 9;
const MIN_TABLE_MOVES: u64 = 350;

/// The whole numbers in a line, in order.
fn numbers(line: &str) -> Vec<u64> {
    line.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// One engine move: the table it started from (a walk's first move only), its actions and Kotlin's two keys after it,
/// and how the engine came to it.
struct Step {
    start: Option<DuelState>,
    actions: Vec<DuelAction>,
    canon: u64,
    structural: u64,
    how: Option<How>,
}

/// How Kotlin's engine came to a move: the walk's seed (its first move only), the seat, the move, where it stood among
/// the seat's `count` moves, and the walk's answers to the decisions it asked, in order.
struct How {
    seed: Option<i64>,
    /// The walk's table's spec, on its first move, when it is not `FxRef.full(seed)`.
    table: Option<serde_json::Value>,
    seat: i32,
    play: FxMove,
    pick: usize,
    count: usize,
    answers: Vec<Vec<i32>>,
}

/// `ParityEffects.moveEl`, read back.
fn fx_move(e: &Element) -> Option<FxMove> {
    let Element::Object(e) = e else { return None };
    let text = |k: &str| e.get(k).and_then(Element::content);
    let int = |k: &str| e.get(k).and_then(Element::int_or_null);
    Some(match text("t")? {
        "activate" => FxMove::Activate { uid: int("uid")?, effect: text("effect")?.into() },
        "normal" => FxMove::NormalSummon { uid: int("uid")?, set: text("set")? == "true" },
        "proc" => FxMove::Procedure { uid: int("uid")?, proc: int("proc")? },
        "phase" => FxMove::Phase(*DuelPhase::ENTRIES.iter().find(|p| p.serial_name() == text("to").unwrap_or(""))?),
        "pass" => FxMove::Pass,
        "resolve" => FxMove::Resolve,
        _ => return None,
    })
}

fn how(object: &neue_core::json::Object, line: &str, bad: &dyn Fn(&str) -> String) -> Result<Option<How>, String> {
    let Some(play) = object.get("move") else { return Ok(None) };
    let int = |k: &str| object.get(k).and_then(Element::int_or_null).ok_or_else(|| bad(&format!("no {k}")));
    let count = |k: &str| int(k).and_then(|n| usize::try_from(n).map_err(|_| bad(&format!("{k} below 0"))));
    let answers = match object.get("answers") {
        Some(Element::Array(items)) => items
            .iter()
            .map(|a| match a {
                Element::Array(xs) => {
                    xs.iter().map(|x| x.int_or_null().ok_or_else(|| bad("an answer not a number"))).collect()
                }
                _ => Err(bad("an answer not a list")),
            })
            .collect::<Result<Vec<Vec<i32>>, String>>()?,
        _ => return Err(bad("no answers")),
    };
    let seed = match object.get("seed") {
        None => None,
        Some(e) => Some(e.content().and_then(|t| t.parse().ok()).ok_or_else(|| bad("a seed not a number"))?),
    };
    // The spec is read as the lane's runner reads its input.
    let table = match object.get("table") {
        None => None,
        Some(_) => Some(
            serde_json::from_str::<serde_json::Value>(line)
                .ok()
                .and_then(|v| v.get("table").cloned())
                .ok_or_else(|| bad("a table's spec not JSON"))?,
        ),
    };
    Ok(Some(How {
        seed,
        table,
        seat: int("seat")?,
        play: fx_move(play).ok_or_else(|| bad("a move the engine does not make"))?,
        pick: count("pick")?,
        count: count("count")?,
        answers,
    }))
}

fn step(line: &str, at: usize) -> Result<Step, String> {
    let bad = |what: &str| format!("move {at}: {what}");
    let element = json::parse(line).map_err(|e| bad(&format!("not JSON: {e}")))?;
    let Element::Object(object) = element else { return Err(bad("not an object")) };
    let start = match object.get("start") {
        None | Some(Element::Null) => None,
        Some(table) => Some(DuelState::read(table, &DuelCodec::JSON).map_err(|e| bad(&format!("its table: {e}")))?),
    };
    let actions = object.get("actions").ok_or_else(|| bad("no actions"))?;
    let actions = Vec::<DuelAction>::read(actions, &DuelCodec::JSON).map_err(|e| bad(&format!("its actions: {e}")))?;
    let key = |name: &str| -> Result<u64, String> {
        object
            .get(name)
            .and_then(Element::content)
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| bad(&format!("no {name}")))
    };
    let how = how(&object, line, &bad)?;
    Ok(Step { start, actions, canon: key("canon")?, structural: key("structural")?, how })
}

fn ordinal<T: PartialEq>(entries: &[T], value: &T) -> i32 {
    i32::try_from(entries.iter().position(|e| e == value).expect("a declared value")).expect("a few")
}

/// `EngineTraceTest.canon`, character for character.
fn canon(s: &DuelState) -> String {
    let mut b = String::with_capacity(4096);
    let list = |b: &mut String, xs: &mut dyn Iterator<Item = Option<i32>>| {
        for x in xs {
            let _ = write!(b, "{},", x.unwrap_or(-1));
        }
        b.push(';');
    };
    let _ =
        write!(b, "{}|{}|{}|", s.turn, s.active, ordinal(neue_core::board::board_card::DuelPhase::ENTRIES, &s.phase));
    for seat in s.seats.iter() {
        let _ = write!(b, "{}:", seat.lp);
        for kind in PileKind::ENTRIES {
            list(&mut b, &mut seat.pile(*kind).iter().map(|u| Some(*u)));
        }
        list(&mut b, &mut seat.monsters.iter().copied());
        list(&mut b, &mut seat.spells.iter().copied());
        let _ = write!(b, "{};", seat.field.unwrap_or(-1));
    }
    list(&mut b, &mut s.emz.iter().copied());
    let mut uids = s.cards.uids().to_vec();
    uids.sort_unstable();
    for uid in uids {
        let c = s.card(uid).expect("a held uid");
        let pos = ordinal(neue_core::board::board_card::CardPosition::ENTRIES, &c.pos);
        let _ = write!(b, "{uid}:{}:{}:{}:{pos}:{}:", c.code, c.owner, c.controller, i32::from(c.token));
        let mut counters: Vec<&(String, i32)> = c.counters.0.iter().collect();
        counters.sort_by(|x, y| kotlin::compare(&x.0, &y.0));
        for (k, v) in counters {
            let _ = write!(b, "{k}={v},");
        }
        b.push(':');
        list(&mut b, &mut c.under.iter().map(|u| Some(*u)));
    }
    for l in s.chain.iter() {
        let _ = write!(b, "{}:{}:{}:", l.seat, l.uid.unwrap_or(-1), i32::from(l.negated));
        list(&mut b, &mut l.targets.iter().map(|u| Some(*u)));
    }
    b.push('|');
    let mut seen: Vec<&(i32, Rc<neue_core::kotlinx::Set<i32>>)> = s.seen.0.iter().collect();
    seen.sort_by_key(|(u, _)| *u);
    for (u, seats) in seen {
        let _ = write!(b, "{u}:");
        let mut v = seats.0.clone();
        v.sort_unstable();
        list(&mut b, &mut v.into_iter().map(Some));
    }
    b.push('|');
    list(&mut b, &mut s.resolved.iter().map(|u| Some(*u)));
    for a in s.attacks.iter() {
        let _ = write!(b, "{}:{}:{};", a.seat, a.attacker, a.target.unwrap_or(-1));
    }
    b
}

/// `EngineTraceTest.structural`: the same fields hashed as they are read.
fn structural(s: &DuelState) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |x: i32| {
        h = (h ^ i64::from(x).cast_unsigned()).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    };
    let count = |n: usize| i32::try_from(n).expect("a list the size of an Int");
    let list = |mix: &mut dyn FnMut(i32), xs: &[Option<i32>]| {
        mix(count(xs.len()));
        for x in xs {
            mix(x.unwrap_or(-1));
        }
    };
    let some = |xs: &[i32]| xs.iter().map(|u| Some(*u)).collect::<Vec<_>>();
    mix(s.turn);
    mix(s.active);
    mix(ordinal(neue_core::board::board_card::DuelPhase::ENTRIES, &s.phase));
    for seat in s.seats.iter() {
        mix(seat.lp);
        for kind in PileKind::ENTRIES {
            list(&mut mix, &some(seat.pile(*kind)));
        }
        list(&mut mix, &seat.monsters);
        list(&mut mix, &seat.spells);
        mix(seat.field.unwrap_or(-1));
    }
    list(&mut mix, &s.emz);
    let mut uids = s.cards.uids().to_vec();
    uids.sort_unstable();
    mix(count(uids.len()));
    for uid in uids {
        let c = s.card(uid).expect("a held uid");
        let pos = ordinal(neue_core::board::board_card::CardPosition::ENTRIES, &c.pos);
        for x in [uid, c.code, c.owner, c.controller, pos, i32::from(c.token)] {
            mix(x);
        }
        let mut counters: Vec<&(String, i32)> = c.counters.0.iter().collect();
        counters.sort_by(|x, y| kotlin::compare(&x.0, &y.0));
        for (k, v) in counters {
            // Kotlin's String.hashCode over UTF-16 units.
            let hash = k.encode_utf16().fold(0_i32, |h, unit| h.wrapping_mul(31).wrapping_add(i32::from(unit)));
            mix(hash);
            mix(*v);
        }
        mix(-7);
        list(&mut mix, &some(&c.under));
    }
    mix(count(s.chain.len()));
    for l in s.chain.iter() {
        mix(l.seat);
        mix(l.uid.unwrap_or(-1));
        mix(i32::from(l.negated));
        list(&mut mix, &some(&l.targets));
    }
    let mut seen: Vec<&(i32, Rc<neue_core::kotlinx::Set<i32>>)> = s.seen.0.iter().collect();
    seen.sort_by_key(|(u, _)| *u);
    mix(count(seen.len()));
    for (u, seats) in seen {
        mix(*u);
        let mut v = seats.0.clone();
        v.sort_unstable();
        mix(count(v.len()));
        for x in v {
            mix(x);
        }
    }
    list(&mut mix, &some(&s.resolved));
    mix(count(s.attacks.len()));
    for a in s.attacks.iter() {
        mix(a.seat);
        mix(a.attacker);
        mix(a.target.unwrap_or(-1));
    }
    h
}

/// FNV-1a over the text's UTF-16 units, as the test hashes its canonical text.
fn hash(text: &str) -> u64 {
    text.encode_utf16().fold(0xcbf2_9ce4_8422_2325, |a: u64, unit| (a ^ u64::from(unit)).wrapping_mul(0x0100_0000_01b3))
}

/// What replaying a trace came to.
struct Replayed {
    moves: u64,
    actions: u64,
    differing: u64,
    first: Vec<String>,
    /// Tables whose place index answered a card's place otherwise than a walk of the table does.
    misplaced: u64,
    /// Moves the port's engine was held to.
    engine_checked: u64,
    /// Moves the port's engine did not come to as Kotlin's did.
    engine_wrong: u64,
    engine_first: Vec<String>,
    /// Each table walked, by its spec (`full` for `FxRef.full`), with its walks and moves, in the order first walked.
    tables: Vec<(String, u64, u64)>,
}

/// Answers a move's decisions with the walk's own answers, in order, and cancels when they run out.
struct Answers {
    answers: Vec<Vec<i32>>,
    asked: usize,
}

impl Chooser for Answers {
    fn choose(&mut self, _d: &Decision) -> Vec<i32> {
        let a = self.answers.get(self.asked).cloned().unwrap_or_else(|| fx_engine::CANCEL.to_vec());
        self.asked += 1;
        a
    }
}

/// The port's engine on one move's starting table: why it did not come to Kotlin's move, if it did not, and the engine
/// state after the move (the table's own when the port's play did not end as Kotlin's).
fn engine_move(t: &FxTable, how: &How, actions: &[DuelAction]) -> (Option<String>, Rc<FxState>) {
    let mut why = Vec::new();
    let seat = fx_engine::next(t);
    if seat != how.seat {
        why.push(format!("the engine names seat {seat} to move, Kotlin's seat {}", how.seat));
    }
    let moves = fx_engine::moves(t, how.seat);
    match moves.iter().position(|m| *m == how.play) {
        None => why.push(format!("{:?} is not among the port's {} moves", how.play, moves.len())),
        Some(at) if at != how.pick || moves.len() != how.count => why.push(format!(
            "{:?} is move {at} of the port's {}, and {} of Kotlin's {}",
            how.play,
            moves.len(),
            how.pick,
            how.count
        )),
        Some(_) => {}
    }
    let mut chooser = Answers { answers: how.answers.clone(), asked: 0 };
    let fx = match fx_engine::play(t, how.seat, &how.play, &mut chooser) {
        FxPlay::Done(done) => {
            if done.actions != actions {
                why.push(format!("{:?} made {:?}, and Kotlin's {:?}", how.play, done.actions, actions));
            }
            Rc::new(done.fx)
        }
        FxPlay::Refused(r) => {
            why.push(format!("{:?} was refused: {r}", how.play));
            t.fx.clone()
        }
        FxPlay::Cancelled => {
            why.push(format!("{:?} was cancelled", how.play));
            t.fx.clone()
        }
    };
    if chooser.asked != how.answers.len() {
        why.push(format!(
            "{:?} asked {} decisions, and Kotlin's walk answered {}",
            how.play,
            chooser.asked,
            how.answers.len()
        ));
    }
    ((!why.is_empty()).then(|| why.join("; ")), fx)
}

/// Replays every move of the trace through the port's rules and counts the tables that differ from Kotlin's; with
/// `engine`, holds the port's engine to every move too.
fn replay(trace: &Path, engine: bool) -> Result<Replayed, String> {
    let text = fs::read_to_string(trace).map_err(|e| format!("cannot read {}: {e}", trace.display()))?;
    let mut out = Replayed {
        moves: 0,
        actions: 0,
        differing: 0,
        first: Vec::new(),
        misplaced: 0,
        engine_checked: 0,
        engine_wrong: 0,
        engine_first: Vec::new(),
        tables: Vec::new(),
    };
    let mut state: Option<Rc<DuelState>> = None;
    let mut fx_table: Option<FxTable> = None;
    // The table the walk under way is on: its place in `out.tables`.
    let mut current: Option<usize> = None;
    for (at, line) in text.lines().enumerate() {
        let step = step(line, at)?;
        if engine {
            let how = step
                .how
                .as_ref()
                .ok_or_else(|| format!("move {at}: the trace does not say how the engine came to it"))?;
            if let Some(seed) = how.seed {
                let (_, t) = match &how.table {
                    Some(spec) => neue_lanes::reference_table(spec),
                    None => fx_ref::full(seed),
                };
                let start =
                    step.start.as_ref().ok_or_else(|| format!("move {at}: a walk's first move with no table"))?;
                let text_of =
                    |s: &DuelState| kotlinx::encode(s, &DuelCodec::JSON).map_err(|e| format!("move {at}: {e}"));
                if text_of(&t.state)? != text_of(start)? {
                    out.engine_wrong += 1;
                    if out.engine_first.len() < 3 {
                        let which = if how.table.is_some() { "its table's spec" } else { "FxRef.full" };
                        out.engine_first
                            .push(format!("move {at}: {which} of seed {seed} is not the walk's first table"));
                    }
                }
                let name = how.table.as_ref().map_or_else(|| "full".to_string(), ToString::to_string);
                current = Some(out.tables.iter().position(|(n, _, _)| *n == name).unwrap_or_else(|| {
                    out.tables.push((name, 0, 0));
                    out.tables.len() - 1
                }));
                if let Some(walked) = current.and_then(|i| out.tables.get_mut(i)) {
                    walked.1 += 1;
                }
                fx_table = Some(t);
            }
        }
        let mut table = match &step.start {
            Some(start) => Rc::new(start.clone()),
            None => state.clone().ok_or_else(|| format!("move {at}: no table to start from"))?,
        };
        for a in &step.actions {
            table = match rules::apply(&table, a, None) {
                Ok(Outcome::Ok(next)) => next,
                Ok(Outcome::Refused(why)) => return Err(format!("move {at}: the port refused {a:?}: {why}")),
                Err(thrown) => return Err(format!("move {at}: the port threw on {a:?}: {thrown}")),
            };
        }
        out.moves += 1;
        out.actions += u64::try_from(step.actions.len()).expect("a count");
        if hash(&canon(&table)) != step.canon || structural(&table) != step.structural {
            out.differing += 1;
            if out.first.len() < 3 {
                out.first.push(format!("move {at}: the table differs from Kotlin's after {:?}", step.actions));
            }
        }
        // Every card's place as the table's index answers it, carried from the table before, against a walk of a copy.
        let copy = DuelState::clone(&table);
        let uids = table.cards.uids().to_vec();
        if uids.iter().any(|u| table.place_of(*u) != copy.place_of(*u)) {
            out.misplaced += 1;
        }
        if engine {
            let how = step.how.as_ref().expect("read above");
            let t = fx_table.take().ok_or_else(|| format!("move {at}: no walk's seed before it"))?;
            let (why, fx) = engine_move(&t, how, &step.actions);
            out.engine_checked += 1;
            if let Some(walked) = current.and_then(|i| out.tables.get_mut(i)) {
                walked.2 += 1;
            }
            if let Some(why) = why {
                out.engine_wrong += 1;
                if out.engine_first.len() < 3 {
                    out.engine_first.push(format!("move {at}: {why}"));
                }
            }
            // The next move starts from the table the physics reached and the engine state the port's play left.
            fx_table = Some(FxTable { state: table.clone(), fx, ..t });
        }
        state = Some(table);
    }
    Ok(out)
}

/// A copy of the walk that holds the first move from line `from` on whose actions write a `how`, up to that move, with
/// that `how` changed. The physics never reads a move's `how`, so only the engine check can refuse it.
fn changed_actions(trace: &Path, target: &Path, from: usize) -> Result<usize, String> {
    const KEY: &str = "\"how\":\"";
    // Where a line's actions begin and end: after its table, before its keys.
    let actions = |line: &str| -> Option<(usize, usize)> {
        let from = line.find(",\"actions\":")?;
        Some((from, from + line[from..].find(",\"canon\":")?))
    };
    let text = fs::read_to_string(trace).map_err(|e| format!("cannot read {}: {e}", trace.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    let at = (from..lines.len())
        .find(|i| actions(lines[*i]).is_some_and(|(a, b)| lines[*i][a..b].contains(KEY)))
        .ok_or_else(|| format!("no move from line {} on writes a how", from + 1))?;
    let seeded = |line: &str| actions(line).is_some_and(|(_, b)| line[b..].contains(",\"seed\":"));
    let first = (0..=at).rev().find(|i| seeded(lines[*i])).ok_or("the changed move's walk has no seed")?;
    let line = lines[at];
    let (from, _) = actions(line).ok_or("no actions")?;
    let start = from + line[from..].find(KEY).ok_or("no how")? + KEY.len();
    let end = start + line[start..].find('"').ok_or("the how is not closed")?;
    let changed = format!("{}changed{}", &line[..start], &line[end..]);
    let mut out = String::new();
    for (i, original) in lines.iter().enumerate().take(at + 1).skip(first) {
        out.push_str(if i == at { &changed } else { original });
        out.push('\n');
    }
    fs::write(target, out).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    Ok(at)
}

/// A copy of the trace from line `from`, a walk's first, with the hash of the move halfway from there to the end changed.
fn changed_copy(trace: &Path, target: &Path, from: usize) -> Result<usize, String> {
    const KEY: &str = "\"canon\":\"";
    let text = fs::read_to_string(trace).map_err(|e| format!("cannot read {}: {e}", trace.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    let at = from + lines.len().saturating_sub(from) / 2;
    let line = lines.get(at).ok_or("the trace is empty")?;
    let start = line.find(KEY).ok_or("the trace's middle move has no canon")? + KEY.len();
    let end = start + line[start..].find('"').ok_or("the trace's canon is not closed")?;
    let canon: u64 = line[start..end].parse().map_err(|_| "the trace's canon is not a number")?;
    let changed = format!("{}{}{}", &line[..start], canon.wrapping_add(1), &line[end..]);
    let mut out = String::with_capacity(text.len() + 1);
    for (i, original) in lines.iter().enumerate().skip(from) {
        out.push_str(if i == at { &changed } else { original });
        out.push('\n');
    }
    fs::write(target, out).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    Ok(at)
}

/// The line the trace's last table's walks begin on: the first walk whose table's spec is the last walk's.
fn last_table(trace: &Path) -> Result<usize, String> {
    let text = fs::read_to_string(trace).map_err(|e| format!("cannot read {}: {e}", trace.display()))?;
    let spec = |line: &str| -> Option<serde_json::Value> {
        if !line.contains(",\"table\":") {
            return None;
        }
        serde_json::from_str::<serde_json::Value>(line).ok()?.get("table").cloned()
    };
    let specs: Vec<(usize, serde_json::Value)> =
        text.lines().enumerate().filter_map(|(i, line)| spec(line).map(|s| (i, s))).collect();
    let (_, last) = specs.last().ok_or("no walk off the full table")?;
    specs.iter().find(|(_, s)| s == last).map(|(i, _)| *i).ok_or_else(|| "no walk on the last table".to_string())
}

/// Each table the trace walks, said, and what is wrong with them: fewer tables than every reference table, or one
/// walked too little.
fn tables_walked(tables: &[(String, u64, u64)]) -> Option<String> {
    for (i, (name, walks, moves)) in tables.iter().enumerate() {
        let name = if name == "full" { "FxRef.full".to_string() } else { format!("table {i}") };
        println!("  {name}: {walks} walks, {moves} moves");
    }
    let thin: Vec<String> = tables
        .iter()
        .enumerate()
        .filter(|(_, (_, _, moves))| *moves < MIN_TABLE_MOVES)
        .map(|(i, (_, _, moves))| format!("table {i} has {moves}"))
        .collect();
    (tables.len() < MIN_TABLES || !thin.is_empty()).then(|| {
        format!(
            "the trace walks {} tables, and must walk at least {MIN_TABLES}, each with at least {MIN_TABLE_MOVES} moves{}",
            tables.len(),
            if thin.is_empty() { String::new() } else { format!(": {}", thin.join(", ")) }
        )
    })
}

/// The negative controls, each on the whole trace's middle and on its last table's walks (laid from a spec): one hash
/// changed, which the replay must refuse, and one move's actions changed where the physics never looks, which the
/// engine check must refuse.
fn controls(trace: &Path, lines: u64) -> Result<(), String> {
    let scratch = tempfile::tempdir().map_err(|e| format!("no scratch folder: {e}"))?;
    let last = last_table(trace)?;
    for (from, actions_from, place) in [
        (0, usize::try_from(lines / 2).map_err(|_| "a trace too long")?, "the trace's middle"),
        (last, last, "the last table's walks"),
    ] {
        let changed = scratch.path().join("trace-changed.jsonl");
        let at = changed_copy(trace, &changed, from)?;
        let noticed = replay(&changed, false)?.differing;
        if noticed == 0 {
            return Err(format!("neue-core passed a trace whose move {at} ({place}) had its hash changed"));
        }
        println!(
            "negative control: the hash of move {at} ({place}) changed, and the replay refused the trace ({noticed} differing)"
        );
        let altered = scratch.path().join("trace-actions.jsonl");
        let at = changed_actions(trace, &altered, actions_from)?;
        let control = replay(&altered, true)?;
        if control.engine_wrong == 0 {
            return Err(format!("the port's engine passed a trace whose move {at} ({place}) had its actions changed"));
        }
        println!(
            "negative control: a how in move {at}'s actions ({place}) changed, and the engine check refused it ({} not as \
             Kotlin's, {} tables differing)",
            control.engine_wrong, control.differing
        );
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read(
        "trace-gate",
        args,
        &[("--trace", Takes::One), ("--min-moves", Takes::One), ("--min-actions", Takes::One)],
    )?;
    let folder = PathBuf::from(args.one("--trace").ok_or("trace-gate needs --trace <folder>")?);
    let floor = |name: &str, default: u64| -> Result<u64, String> {
        match args.one(name) {
            Some(text) => text.parse().map_err(|_| format!("{name} is not a number")),
            None => Ok(default),
        }
    };
    let (min_moves, min_actions) = (floor("--min-moves", MIN_MOVES)?, floor("--min-actions", MIN_ACTIONS)?);

    let trace = folder.join("trace.jsonl");
    let kotlin = fs::read_to_string(folder.join("kotlin.txt"))
        .map_err(|e| format!("cannot read kotlin.txt in {}: {e}", folder.display()))?;
    let kotlin_line = kotlin.lines().next().unwrap_or_default();
    let (kotlin_moves, kotlin_actions) = match numbers(kotlin_line).as_slice() {
        [moves, actions, ..] if kotlin_line.starts_with("moves ") => (*moves, *actions),
        _ => return Err(format!("kotlin.txt does not begin with its counts: {kotlin_line:?}")),
    };
    let lines =
        fs::read_to_string(&trace).map_err(|e| format!("cannot read {}: {e}", trace.display()))?.lines().count() as u64;

    let replayed = replay(&trace, true)?;
    let (moves, actions, differing) = (replayed.moves, replayed.actions, replayed.differing);
    println!("Kotlin:    moves {kotlin_moves}, actions {kotlin_actions}, trace lines {lines}");
    println!(
        "neue-core: moves {moves}, actions {actions}, tables differing from Kotlin's: {differing}, misplaced by the index: {}",
        replayed.misplaced
    );
    for line in &replayed.first {
        println!("  {line}");
    }
    println!(
        "engine:    moves held to Kotlin's {}, not come to as Kotlin's: {}",
        replayed.engine_checked, replayed.engine_wrong
    );
    for line in &replayed.engine_first {
        println!("  {line}");
    }
    let walked = tables_walked(&replayed.tables);

    let mut wrong = Vec::new();
    if differing != 0 {
        wrong.push(format!("{differing} tables differ from Kotlin's"));
    }
    if replayed.engine_wrong != 0 {
        wrong.push(format!(
            "the port's engine did not come to {} of Kotlin's moves as Kotlin did",
            replayed.engine_wrong
        ));
    }
    if replayed.engine_checked != moves {
        wrong.push(format!("the port's engine was held to {} of {moves} moves", replayed.engine_checked));
    }
    if replayed.misplaced != 0 {
        wrong.push(format!("{} tables' place index answered otherwise than a walk of the table", replayed.misplaced));
    }
    if moves != kotlin_moves || actions != kotlin_actions {
        wrong.push(format!(
            "neue-core replayed {moves} moves and {actions} actions, and Kotlin wrote {kotlin_moves} and {kotlin_actions}"
        ));
    }
    if lines != kotlin_moves {
        wrong.push(format!("the trace holds {lines} lines for Kotlin's {kotlin_moves} moves"));
    }
    wrong.extend(walked);
    if kotlin_moves < min_moves || kotlin_actions < min_actions {
        wrong.push(format!(
            "the trace is {kotlin_moves} moves and {kotlin_actions} actions, under the floor of {min_moves} and {min_actions}"
        ));
    }
    if !wrong.is_empty() {
        return Err(format!("the engine trace gate failed:\n  {}", wrong.join("\n  ")));
    }

    controls(&trace, lines)?;
    println!(
        "engine trace gate: {moves} moves, {actions} actions, 0 differing; the port's engine came to all {moves} as Kotlin's"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_fnv_over_utf16_units() {
        assert_eq!(hash(""), 0xcbf2_9ce4_8422_2325);
        assert_ne!(hash("a"), hash("b"));
        assert_ne!(hash("\u{1f600}"), hash("\u{fffd}"));
    }

    #[test]
    fn an_empty_table_has_its_canonical_text() {
        let s = DuelState::default();
        assert_eq!(
            canon(&s),
            "1|0|0|8000:;;;;;-1,-1,-1,-1,-1,;-1,-1,-1,-1,-1,;-1;8000:;;;;;-1,-1,-1,-1,-1,;-1,-1,-1,-1,-1,;-1;-1,-1,;||;"
        );
    }

    #[test]
    fn a_walk_off_the_full_table_names_its_table() {
        let line = |extra: &str| {
            format!(
                r#"{{"start":null,"actions":[],"canon":"1","structural":"2","seed":3{extra},"seat":0,"move":{{"t":"pass"}},"pick":0,"count":1,"answers":[[1,2]]}}"#
            )
        };
        let full = step(&line(""), 0).expect("a move on the full table");
        let how = full.how.expect("how it came to it");
        assert_eq!((how.seed, how.table, how.answers), (Some(3), None, vec![vec![1, 2]]));

        let spec = r#"{"you":{"hand":[1]},"turn":2,"seed":11,"book":["x"]}"#;
        let laid = step(&line(&format!(r#","table":{spec}"#)), 0).expect("a move on another table");
        let table = laid.how.expect("how it came to it").table.expect("its table");
        assert_eq!(table, serde_json::from_str::<serde_json::Value>(spec).expect("JSON"));
    }
}
