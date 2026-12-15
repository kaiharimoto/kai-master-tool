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
//! `canon`, `structural` and the hash are the test's own, not the app's, so they are here and not in the port.
//! `tools/perf/duel-physics`, the prototype this gate first held, is left as `docs/perf/LANGUAGE.md` measured it.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use neue_core::duel::action::DuelAction;
use neue_core::duel::log::DuelCodec;
use neue_core::duel::rules::{self, Outcome};
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::kotlinx::Typed;

use crate::args::{Args, Takes};

/// The fewest engine moves a trace may hold. The reference run is 400 seeded walks: 11,959 moves, 28,638 actions.
const MIN_MOVES: u64 = 10_000;
const MIN_ACTIONS: u64 = 25_000;

/// The whole numbers in a line, in order.
fn numbers(line: &str) -> Vec<u64> {
    line.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// One engine move: the table it started from (a walk's first move only), its actions and Kotlin's two keys after it.
struct Step {
    start: Option<DuelState>,
    actions: Vec<DuelAction>,
    canon: u64,
    structural: u64,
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
    Ok(Step { start, actions, canon: key("canon")?, structural: key("structural")? })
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
    let mut seen: Vec<&(i32, neue_core::kotlinx::Set<i32>)> = s.seen.0.iter().collect();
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
    let mut seen: Vec<&(i32, neue_core::kotlinx::Set<i32>)> = s.seen.0.iter().collect();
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
}

/// Replays every move of the trace through the port's rules and counts the tables that differ from Kotlin's.
fn replay(trace: &Path) -> Result<Replayed, String> {
    let text = fs::read_to_string(trace).map_err(|e| format!("cannot read {}: {e}", trace.display()))?;
    let mut out = Replayed { moves: 0, actions: 0, differing: 0, first: Vec::new(), misplaced: 0 };
    let mut state: Option<Rc<DuelState>> = None;
    for (at, line) in text.lines().enumerate() {
        let step = step(line, at)?;
        let mut table = match step.start {
            Some(start) => Rc::new(start),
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
        state = Some(table);
    }
    Ok(out)
}

/// A copy of the trace with the hash of its middle move changed.
fn changed_copy(trace: &Path, target: &Path) -> Result<usize, String> {
    const KEY: &str = "\"canon\":\"";
    let text = fs::read_to_string(trace).map_err(|e| format!("cannot read {}: {e}", trace.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.len() / 2;
    let line = lines.get(at).ok_or("the trace is empty")?;
    let start = line.find(KEY).ok_or("the trace's middle move has no canon")? + KEY.len();
    let end = start + line[start..].find('"').ok_or("the trace's canon is not closed")?;
    let canon: u64 = line[start..end].parse().map_err(|_| "the trace's canon is not a number")?;
    let changed = format!("{}{}{}", &line[..start], canon.wrapping_add(1), &line[end..]);
    let mut out = String::with_capacity(text.len() + 1);
    for (i, original) in lines.iter().enumerate() {
        out.push_str(if i == at { &changed } else { original });
        out.push('\n');
    }
    fs::write(target, out).map_err(|e| format!("cannot write {}: {e}", target.display()))?;
    Ok(at)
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

    let replayed = replay(&trace)?;
    let (moves, actions, differing) = (replayed.moves, replayed.actions, replayed.differing);
    println!("Kotlin:    moves {kotlin_moves}, actions {kotlin_actions}, trace lines {lines}");
    println!(
        "neue-core: moves {moves}, actions {actions}, tables differing from Kotlin's: {differing}, misplaced by the index: {}",
        replayed.misplaced
    );
    for line in &replayed.first {
        println!("  {line}");
    }

    let mut wrong = Vec::new();
    if differing != 0 {
        wrong.push(format!("{differing} tables differ from Kotlin's"));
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
    if kotlin_moves < min_moves || kotlin_actions < min_actions {
        wrong.push(format!(
            "the trace is {kotlin_moves} moves and {kotlin_actions} actions, under the floor of {min_moves} and {min_actions}"
        ));
    }
    if !wrong.is_empty() {
        return Err(format!("the engine trace gate failed:\n  {}", wrong.join("\n  ")));
    }

    // The negative control: one hash changed, and the replay must say so.
    let scratch = tempfile::tempdir().map_err(|e| format!("no scratch folder: {e}"))?;
    let changed = scratch.path().join("trace-changed.jsonl");
    let at = changed_copy(&trace, &changed)?;
    let noticed = replay(&changed)?.differing;
    if noticed == 0 {
        return Err(format!("neue-core passed a trace whose move {at} had its hash changed"));
    }
    println!("negative control: the hash of move {at} changed, and the replay refused the trace ({noticed} differing)");
    println!("engine trace gate: {moves} moves, {actions} actions, 0 differing");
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
}
