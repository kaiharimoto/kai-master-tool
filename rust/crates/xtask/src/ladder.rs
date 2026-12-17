//! `cargo xtask ladder-gate`: the ladder's players in `neue_core::duel::search` against Kotlin's, at the app's own
//! strengths.
//!
//! The `search-ladder` lane holds the ladder's players to Kotlin's on six games cut to two turns, each decision giving
//! up after 320 checks, so that a debug build runs it. `LadderTraceTest` in `app/core` plays the ladder as
//! `LadderRun.play` does: ten turns, the search at Fast (5,000 engine moves and 8 worlds a decision) with nothing
//! cancelled, each pair of the greedy player, search v0 and search v1 from both seats on the ladder's first nine seeds
//! (the bench's nine pairings of decks). Then search v0 at Strong, the table's own (25,000 engine moves and 16 worlds a
//! decision), against the greedy player and against v0 at Fast, from both seats on three of those seeds (R4.5). It
//! writes every game's final log (`games.jsonl`), every cue with the door its player was handed and every call and
//! decision the player made (`cues.jsonl`), and what it counted (`kotlin.txt`).
//!
//! This command cues the port's player of each seat through a door that answers from Kotlin's record, as the lane
//! does: it is the lane's own runner, `search-ladder`, with no check cancelling a decision. Every call, every decision
//! and how each game ended must be Kotlin's. Then what makes its green mean something:
//!
//! - as many games, cues, decisions and calls as Kotlin counted, and each game's cues as many as its line says;
//! - no fewer than the floors, so a trace of nothing cannot pass, and the Strong games' own, so they cannot vanish under
//!   the Fast games' counts;
//! - a copy of the trace with one recorded move changed is refused by the comparison alone.
//!
//! It is built in release (`cargo run --release -p xtask -- ladder-gate …`): a Fast decision in a debug build takes
//! seconds where Kotlin's takes a few hundredths. The games are replayed side by side, one to a thread (`--jobs`, the
//! system's threads by default), and `--show` says how many differences to print.
//!
//! It found what the lane's 320 checks never reached: two orders of attacks leave equal tables whose `seen` maps hold
//! their keys in different orders, Kotlin's `Map.equals` reads no order and the port's did, so the battle plan planned
//! a table again that Kotlin's found, and the search's count of engine moves moved (`kotlinx::Map::same`).

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use neue_lanes::LANES;
use serde_json::{Value, json};

use crate::args::{Args, Takes};

/// The fewest games, cues and decisions a trace may hold. The reference export is nine of the ladder's seeds, each
/// played by three pairs at Fast from both seats, then six of them played by two pairs with search v0 at Strong: 78
/// games, 1,933 cues, 3,031 decisions and 9,579 calls (the Fast games alone were 54, 1,325, 2,053 and 6,600). The games
/// are fixed by the seeds and pairs, so their floor is the count; the cues and decisions are how the players played, so
/// theirs leave room for a change to the players that Kotlin and the port make together.
const MIN_GAMES: u64 = 78;
const MIN_CUES: u64 = 1_600;
const MIN_DECISIONS: u64 = 2_500;

/// The fewest games a player at Strong plays in the trace, and the fewest decisions those games hold. The reference
/// export has 24 games at Strong, with 978 decisions.
const MIN_STRONG_GAMES: u64 = 24;
const MIN_STRONG_DECISIONS: u64 = 800;

/// The ladder's id of search v0 at Strong (`LadderPlayers.STRONG`).
const STRONG: &str = "search-v0/field/strong";

/// The lane whose runner cues the port's players.
const LANE: &str = "search-ladder";

/// A count of checks no decision reaches: the lane's runner cancels a decision past its `checks`, and the ladder never.
const NEVER: i32 = i32::MAX;

/// The thread a game is replayed on: room for the search's recursion, more than a spawned thread's default.
const STACK: usize = 64 << 20;

/// One game Kotlin played: its line in `games.jsonl`.
struct Game {
    id: u64,
    name: String,
    players: Value,
    record: Value,
    floor: Value,
    result: String,
    /// The cues its line says it was cued.
    cues: u64,
}

/// One cue Kotlin's player was given: the door, and the calls and decisions it made.
struct Cue {
    line: usize,
    /// The door: the seat, what for, where the table stood and every reply, as the lane's input holds a cue.
    door: Value,
    calls: Vec<String>,
}

/// A trace read: each game with its cues, in order.
struct Trace {
    games: Vec<(Game, Vec<Cue>)>,
}

fn lines(path: &Path) -> Result<Vec<(usize, Value)>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    text.lines()
        .enumerate()
        .map(|(at, line)| {
            serde_json::from_str(line).map(|v| (at, v)).map_err(|e| format!("{name} line {}: not JSON: {e}", at + 1))
        })
        .collect()
}

fn count(v: &Value, key: &str, what: &str) -> Result<u64, String> {
    v.get(key).and_then(Value::as_u64).ok_or_else(|| format!("{what}: no {key}"))
}

fn word(v: &Value, key: &str, what: &str) -> Result<String, String> {
    v.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{what}: no {key}"))
}

fn part(v: &Value, key: &str, what: &str) -> Result<Value, String> {
    v.get(key).cloned().ok_or_else(|| format!("{what}: no {key}"))
}

/// Reads `games.jsonl` and `cues.jsonl`: each game once, each cue of a known game, numbered from 0 in order.
fn read(folder: &Path) -> Result<Trace, String> {
    let mut games: Vec<(Game, Vec<Cue>)> = Vec::new();
    for (at, v) in lines(&folder.join("games.jsonl"))? {
        let what = format!("games.jsonl line {}", at + 1);
        let id = count(&v, "game", &what)?;
        if games.iter().any(|(g, _)| g.id == id) {
            return Err(format!("{what}: game {id} twice"));
        }
        let game = Game {
            id,
            name: word(&v, "name", &what)?,
            players: part(&v, "players", &what)?,
            record: part(&v, "record", &what)?,
            floor: part(&v, "floor", &what)?,
            result: word(&v, "result", &what)?,
            cues: count(&v, "cues", &what)?,
        };
        games.push((game, Vec::new()));
    }
    for (at, v) in lines(&folder.join("cues.jsonl"))? {
        let what = format!("cues.jsonl line {}", at + 1);
        let id = count(&v, "game", &what)?;
        let (_, cues) =
            games.iter_mut().find(|(g, _)| g.id == id).ok_or_else(|| format!("{what}: no game {id} in games.jsonl"))?;
        let n = count(&v, "cue", &what)?;
        if n != cues.len() as u64 {
            return Err(format!("{what}: cue {n} of game {id}, where cue {} comes next", cues.len()));
        }
        let calls = match v.get("calls") {
            Some(Value::Array(calls)) => calls
                .iter()
                .map(|c| c.as_str().map(str::to_string).ok_or_else(|| format!("{what}: a call not in words")))
                .collect::<Result<Vec<String>, String>>()?,
            _ => return Err(format!("{what}: no calls")),
        };
        let door = json!({
            "seat": part(&v, "seat", &what)?,
            "kind": part(&v, "kind", &what)?,
            "at": part(&v, "at", &what)?,
            "replies": part(&v, "replies", &what)?,
        });
        cues.push(Cue { line: at, door, calls });
    }
    Ok(Trace { games })
}

/// The calls of each cue in the runner's answer, packed as the lane packs a large answer or not.
fn unpacked(v: &Value) -> Option<Vec<String>> {
    match v {
        Value::Array(calls) => calls.iter().map(|c| c.as_str().map(str::to_string)).collect(),
        Value::String(packed) => unpacked(&serde_json::from_str(packed).ok()?),
        _ => None,
    }
}

/// The runner's answer to a game: each cue's calls, and how the game ended.
fn answer_of(v: &Value) -> Option<(Vec<Vec<String>>, String)> {
    let cues = match v.get("cues")? {
        Value::String(packed) => serde_json::from_str(packed).ok()?,
        other => other.clone(),
    };
    let cues = cues.as_array()?.iter().map(unpacked).collect::<Option<Vec<_>>>()?;
    Some((cues, v.get("result")?.as_str()?.to_string()))
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_else(|| "a panic".to_string())
}

/// What the port made of one game.
struct Made {
    cues: Vec<Vec<String>>,
    result: String,
    millis: u128,
}

/// The game's cues replayed by the lane's runner: the port's players, each cued through Kotlin's door.
fn replay_game(answer: fn(&Value) -> Value, game: &Game, cues: &[Cue]) -> Result<Made, String> {
    let input = json!({
        "players": game.players,
        "checks": NEVER,
        "record": game.record,
        "floor": game.floor,
        "cues": cues.iter().map(|c| c.door.clone()).collect::<Vec<_>>(),
    });
    let started = Instant::now();
    let out = panic::catch_unwind(AssertUnwindSafe(|| answer(&input)))
        .map_err(|p| format!("the port panicked: {}", panic_text(p.as_ref())))?;
    let (made, result) = answer_of(&out).ok_or("the runner's answer is not the lane's shape")?;
    if made.len() != cues.len() {
        return Err(format!("the port answered {} cues of {}", made.len(), cues.len()));
    }
    Ok(Made { cues: made, result, millis: started.elapsed().as_millis() })
}

/// What replaying a trace came to.
#[derive(Default)]
struct Replayed {
    games: u64,
    cues: u64,
    decisions: u64,
    calls: u64,
    /// Kotlin's decisions and calls, counted in the trace.
    kotlin_decisions: u64,
    kotlin_calls: u64,
    /// Cues whose calls were not Kotlin's, and games that did not end as Kotlin's did or could not be replayed.
    differing: u64,
    games_wrong: u64,
    first: Vec<String>,
}

fn decisions(calls: &[String]) -> u64 {
    calls.iter().filter(|c| c.starts_with("decide ")).count() as u64
}

/// The first place two lists of calls part, in words.
fn parting(kotlin: &[String], port: &[String]) -> String {
    let at = kotlin.iter().zip(port).take_while(|(a, b)| a == b).count();
    let shown = |calls: &[String]| calls.get(at).map_or_else(|| "nothing".to_string(), |c| format!("{c:?}"));
    format!("call {at}: Kotlin's {}, the port's {}", shown(kotlin), shown(port))
}

/// Replays every game with cues, `jobs` at a time, and holds each cue and game to Kotlin's.
fn replay(trace: &Trace, jobs: usize, quiet: bool, show: usize) -> Result<Replayed, String> {
    let answer = LANES.iter().find(|l| l.name == LANE).map(|l| l.answer).ok_or(format!("no {LANE} lane"))?;
    let next = AtomicUsize::new(0);
    let made: Vec<Mutex<Option<Result<Made, String>>>> = trace.games.iter().map(|_| Mutex::new(None)).collect();
    thread::scope(|scope| -> Result<(), String> {
        let mut workers = Vec::new();
        for _ in 0..jobs.clamp(1, trace.games.len().max(1)) {
            let worker = thread::Builder::new().stack_size(STACK).spawn_scoped(scope, || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((game, cues)) = trace.games.get(i) else { break };
                    let r = replay_game(answer, game, cues);
                    if !quiet {
                        match &r {
                            Ok(m) => {
                                println!("  game {} ({}): {} cues in {} ms", game.id, game.name, cues.len(), m.millis);
                            }
                            Err(why) => println!("  game {} ({}): {why}", game.id, game.name),
                        }
                    }
                    *made[i].lock().expect("a worker panicked holding the lock") = Some(r);
                }
            });
            workers.push(worker.map_err(|e| format!("no thread: {e}"))?);
        }
        for w in workers {
            w.join().map_err(|p| format!("a worker panicked: {}", panic_text(p.as_ref())))?;
        }
        Ok(())
    })?;
    let mut out = Replayed::default();
    for ((game, cues), made) in trace.games.iter().zip(made) {
        out.games += 1;
        for c in cues {
            out.kotlin_decisions += decisions(&c.calls);
            out.kotlin_calls += c.calls.len() as u64;
        }
        let made = match made.into_inner().expect("no worker holds it").ok_or("a game not replayed")? {
            Ok(made) => made,
            Err(why) => {
                out.games_wrong += 1;
                out.first.push(format!("game {} ({}): {why}", game.id, game.name));
                continue;
            }
        };
        if made.result != game.result {
            out.games_wrong += 1;
            if out.first.len() < show {
                out.first.push(format!(
                    "game {} ({}) ended {}, and Kotlin's {}",
                    game.id, game.name, made.result, game.result
                ));
            }
        }
        for (k, (c, port)) in cues.iter().zip(&made.cues).enumerate() {
            out.cues += 1;
            out.decisions += decisions(port);
            out.calls += port.len() as u64;
            if *port != c.calls {
                out.differing += 1;
                if out.first.len() < show {
                    out.first.push(format!(
                        "game {} ({}), cue {k} (cues.jsonl line {}): {}",
                        game.id,
                        game.name,
                        c.line + 1,
                        parting(&c.calls, port)
                    ));
                }
            }
        }
    }
    Ok(out)
}

/// The engine move a call makes, if it is one: `engine <move> <answers>…`.
fn engine_move(call: &str) -> Option<&str> {
    call.strip_prefix("engine ")?.split(' ').next().filter(|m| !m.is_empty())
}

/// A copy of the trace that holds one game, up to its first cue at or after line `from` of `cues.jsonl` that makes an
/// engine move, with that move changed into another Kotlin's players made. The comparison alone must refuse it.
fn changed_copy(trace: &Path, target: &Path, from: usize) -> Result<(u64, usize), String> {
    let cues = lines(&trace.join("cues.jsonl"))?;
    let moves = |v: &Value| -> Vec<String> {
        v.get("calls")
            .and_then(Value::as_array)
            .map(|calls| calls.iter().filter_map(Value::as_str).filter_map(engine_move).map(str::to_string).collect())
            .unwrap_or_default()
    };
    let at = (from..cues.len())
        .find(|i| !moves(&cues[*i].1).is_empty())
        .ok_or_else(|| format!("no cue from cues.jsonl line {} on makes an engine move", from + 1))?;
    let (_, cue) = &cues[at];
    let mine = moves(cue)[0].clone();
    let other = cues
        .iter()
        .flat_map(|(_, v)| moves(v))
        .find(|m| *m != mine)
        .ok_or("no other engine move in the trace to change it into")?;
    let id = count(cue, "game", "the changed cue")?;
    let mut changed = cue.clone();
    let calls = changed.get_mut("calls").and_then(Value::as_array_mut).ok_or("no calls")?;
    let call = calls.iter_mut().find(|c| c.as_str().and_then(engine_move).is_some()).ok_or("no engine call")?;
    let text =
        call.as_str().ok_or("a call not in words")?.replacen(&format!("engine {mine}"), &format!("engine {other}"), 1);
    *call = Value::String(text);

    let mut games = String::new();
    for (_, g) in lines(&trace.join("games.jsonl"))? {
        if g.get("game").and_then(Value::as_u64) == Some(id) {
            games.push_str(&g.to_string());
            games.push('\n');
        }
    }
    let mut out = String::new();
    for (i, (_, v)) in cues.iter().enumerate().take(at + 1) {
        if v.get("game").and_then(Value::as_u64) == Some(id) {
            out.push_str(&if i == at { changed.to_string() } else { v.to_string() });
            out.push('\n');
        }
    }
    fs::create_dir_all(target).map_err(|e| format!("cannot make {}: {e}", target.display()))?;
    fs::write(target.join("games.jsonl"), games).map_err(|e| format!("cannot write the changed games: {e}"))?;
    fs::write(target.join("cues.jsonl"), out).map_err(|e| format!("cannot write the changed cues: {e}"))?;
    Ok((id, at))
}

/// The whole numbers in a line, in order.
fn numbers(line: &str) -> Vec<u64> {
    line.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// What a trace holds, as `kotlin.txt` counts it, or the floors under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Counts {
    games: u64,
    cues: u64,
    decisions: u64,
    calls: u64,
}

/// `kotlin.txt`'s counts, its first line: `games G, cues C, decisions D, calls K`.
fn kotlin_counts(folder: &Path) -> Result<Counts, String> {
    let kotlin = fs::read_to_string(folder.join("kotlin.txt"))
        .map_err(|e| format!("cannot read kotlin.txt in {}: {e}", folder.display()))?;
    let first = kotlin.lines().next().unwrap_or_default();
    for line in kotlin.lines().skip(1).take(4) {
        println!("Kotlin: {line}");
    }
    match numbers(first).as_slice() {
        [games, cues, decisions, calls, ..] if first.starts_with("games ") => {
            Ok(Counts { games: *games, cues: *cues, decisions: *decisions, calls: *calls })
        }
        _ => Err(format!("kotlin.txt does not begin with its counts: {first:?}")),
    }
}

/// The games a player at Strong plays in a trace, and the decisions Kotlin's players made in them.
fn strong(trace: &Trace) -> (u64, u64) {
    let games: Vec<&(Game, Vec<Cue>)> = trace
        .games
        .iter()
        .filter(|(g, _)| g.players.as_array().is_some_and(|ps| ps.iter().any(|p| p.as_str() == Some(STRONG))))
        .collect();
    let made = games.iter().flat_map(|(_, cues)| cues).map(|c| decisions(&c.calls)).sum();
    (games.len() as u64, made)
}

/// The line in `cues.jsonl` of the first cue of the first game a player at Strong plays.
fn first_strong_cue(trace: &Trace) -> Result<usize, String> {
    trace
        .games
        .iter()
        .filter(|(g, _)| g.players.as_array().is_some_and(|ps| ps.iter().any(|p| p.as_str() == Some(STRONG))))
        .filter_map(|(_, cues)| cues.first().map(|c| c.line))
        .min()
        .ok_or_else(|| "no game at Strong with a cue".to_string())
}

/// Everything wrong with a replay: a cue or a game not Kotlin's, a count not Kotlin's, a trace under the floors.
fn judged(trace: &Trace, replayed: &Replayed, kotlin: Counts, floors: Counts) -> Vec<String> {
    let mut wrong = Vec::new();
    let (strong_games, strong_decisions) = strong(trace);
    if strong_games < MIN_STRONG_GAMES || strong_decisions < MIN_STRONG_DECISIONS {
        wrong.push(format!(
            "the trace has {strong_games} games at Strong with {strong_decisions} decisions, under the floor of \
             {MIN_STRONG_GAMES} and {MIN_STRONG_DECISIONS}"
        ));
    }
    if replayed.differing != 0 {
        wrong.push(format!("{} cues' calls and decisions differ from Kotlin's", replayed.differing));
    }
    if replayed.games_wrong != 0 {
        wrong.push(format!("{} games did not end as Kotlin's or could not be replayed", replayed.games_wrong));
    }
    for (game, cues) in &trace.games {
        if game.cues != cues.len() as u64 {
            wrong.push(format!("game {} says {} cues, and cues.jsonl holds {}", game.id, game.cues, cues.len()));
        }
    }
    let port =
        Counts { games: replayed.games, cues: replayed.cues, decisions: replayed.decisions, calls: replayed.calls };
    if port != kotlin {
        wrong.push(format!("the port replayed {port:?}, and Kotlin counted {kotlin:?}"));
    }
    if (replayed.kotlin_decisions, replayed.kotlin_calls) != (kotlin.decisions, kotlin.calls) {
        wrong.push(format!(
            "the trace holds {} decisions and {} calls, and Kotlin counted {} and {}",
            replayed.kotlin_decisions, replayed.kotlin_calls, kotlin.decisions, kotlin.calls
        ));
    }
    if kotlin.games < floors.games || kotlin.cues < floors.cues || kotlin.decisions < floors.decisions {
        wrong.push(format!(
            "the trace is {} games, {} cues and {} decisions, under the floor of {}, {} and {}",
            kotlin.games, kotlin.cues, kotlin.decisions, floors.games, floors.cues, floors.decisions
        ));
    }
    wrong
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read(
        "ladder-gate",
        args,
        &[
            ("--trace", Takes::One),
            ("--min-games", Takes::One),
            ("--min-cues", Takes::One),
            ("--min-decisions", Takes::One),
            ("--jobs", Takes::One),
            ("--show", Takes::One),
        ],
    )?;
    let folder = PathBuf::from(args.one("--trace").ok_or("ladder-gate needs --trace <folder>")?);
    let number = |name: &str, default: u64| -> Result<u64, String> {
        match args.one(name) {
            Some(text) => text.parse().map_err(|_| format!("{name} is not a number")),
            None => Ok(default),
        }
    };
    let floors = Counts {
        games: number("--min-games", MIN_GAMES)?,
        cues: number("--min-cues", MIN_CUES)?,
        decisions: number("--min-decisions", MIN_DECISIONS)?,
        calls: 0,
    };
    let threads = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get) as u64;
    let jobs = usize::try_from(number("--jobs", threads)?.max(1)).map_err(|_| "--jobs is too many")?;
    let show = usize::try_from(number("--show", 5)?).map_err(|_| "--show is too many")?;
    if cfg!(debug_assertions) {
        println!(
            "ladder-gate: a debug build; the gate is built in release (cargo run --release -p xtask -- ladder-gate)"
        );
    }

    let kotlin = kotlin_counts(&folder)?;
    let trace = read(&folder)?;
    let started = Instant::now();
    let replayed = replay(&trace, jobs, false, show)?;
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "Kotlin:    games {}, cues {}, decisions {}, calls {}",
        kotlin.games, kotlin.cues, kotlin.decisions, kotlin.calls
    );
    println!(
        "neue-core: games {}, cues {}, decisions {}, calls {}; cues not as Kotlin's: {}, games not as Kotlin's: {} \
         ({seconds:.1} s on {jobs} threads)",
        replayed.games, replayed.cues, replayed.decisions, replayed.calls, replayed.differing, replayed.games_wrong
    );
    for line in &replayed.first {
        println!("  {line}");
    }
    let (strong_games, strong_decisions) = strong(&trace);
    println!("at Strong: {strong_games} games, {strong_decisions} decisions");
    let wrong = judged(&trace, &replayed, kotlin, floors);
    if !wrong.is_empty() {
        return Err(format!("the ladder gate failed:\n  {}", wrong.join("\n  ")));
    }

    // The negative controls: one recorded move changed into another, at the middle of the cues and in the first game at
    // Strong, and the comparison alone must refuse each.
    let cues = lines(&folder.join("cues.jsonl"))?.len();
    for (from, place) in [(cues / 2, "the middle"), (first_strong_cue(&trace)?, "a game at Strong")] {
        let scratch = tempfile::tempdir().map_err(|e| format!("no scratch folder: {e}"))?;
        let (game, at) = changed_copy(&folder, scratch.path(), from)?;
        let control = replay(&read(scratch.path())?, jobs, true, show)?;
        if control.differing == 0 {
            return Err(format!(
                "the port passed a trace whose cue on cues.jsonl line {} (game {game}, {place}) had its move changed",
                at + 1
            ));
        }
        println!(
            "negative control: an engine move on cues.jsonl line {} (game {game}, {place}) changed, and the comparison \
             refused it ({} cues differing)",
            at + 1,
            control.differing
        );
    }
    println!(
        "ladder gate: {} games, {} cues, {} decisions and {} calls, every one Kotlin's",
        replayed.games, replayed.cues, replayed.decisions, replayed.calls
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packed_answer_and_a_plain_one_read_the_same() {
        let plain = json!({ "cues": [["settle", "decide none"], ["ops go first"]], "result": "0:lp:3" });
        let packed = json!({ "cues": ["[\"settle\",\"decide none\"]", ["ops go first"]], "result": "0:lp:3" });
        let whole = json!({ "cues": "[[\"settle\",\"decide none\"],[\"ops go first\"]]", "result": "0:lp:3" });
        let read = answer_of(&plain).expect("the lane's shape");
        assert_eq!(
            read.0,
            vec![vec!["settle".to_string(), "decide none".to_string()], vec!["ops go first".to_string()]]
        );
        assert_eq!(read.1, "0:lp:3");
        assert_eq!(answer_of(&packed).expect("packed"), read);
        assert_eq!(answer_of(&whole).expect("packed whole"), read);
        assert!(answer_of(&json!({ "cues": [[1]], "result": "x" })).is_none());
    }

    #[test]
    fn an_engine_call_names_its_move() {
        assert_eq!(engine_move("engine a12:e1 0<?"), Some("a12:e1"));
        assert_eq!(engine_move("engine x "), Some("x"));
        assert_eq!(engine_move("ops end"), None);
        assert_eq!(engine_move("decide none all 0"), None);
    }

    #[test]
    fn calls_part_where_they_first_differ() {
        let k: Vec<String> = ["settle", "engine n1 "].iter().map(|s| (*s).to_string()).collect();
        let p: Vec<String> = ["settle", "engine n2 "].iter().map(|s| (*s).to_string()).collect();
        assert_eq!(parting(&k, &p), "call 1: Kotlin's \"engine n1 \", the port's \"engine n2 \"");
        assert_eq!(parting(&k, &k[..1]), "call 1: Kotlin's \"engine n1 \", the port's nothing");
    }

    #[test]
    fn the_control_changes_one_move_into_another() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
        fs::create_dir_all(&from).expect("a folder");
        let game = |n: u64| json!({ "game": n, "name": "g", "players": [], "record": "", "floor": 0, "result": "", "cues": 2 });
        let cue = |g: u64, n: u64, calls: Value| json!({ "game": g, "cue": n, "seat": 0, "kind": "PLAY", "at": {}, "replies": [], "calls": calls });
        fs::write(from.join("games.jsonl"), format!("{}\n{}\n", game(0), game(1))).expect("written");
        let cues = [
            cue(0, 0, json!(["engine n4 0<1", "decide a"])),
            cue(0, 1, json!(["ops end"])),
            cue(1, 0, json!(["settle"])),
            cue(1, 1, json!(["decide b", "engine a7:e1 ", "engine n4 "])),
        ];
        let text: Vec<String> = cues.iter().map(ToString::to_string).collect();
        fs::write(from.join("cues.jsonl"), text.join("\n") + "\n").expect("written");

        // The first cue at or after the middle that makes an engine move, its first such move made another's.
        assert_eq!(changed_copy(&from, &to, 2).expect("a copy"), (1, 3));
        let trace = read(&to).expect("the copy reads");
        assert_eq!(trace.games.len(), 1);
        let (g, kept) = &trace.games[0];
        assert_eq!((g.id, kept.len()), (1, 2));
        assert_eq!(kept[0].calls, vec!["settle".to_string()]);
        assert_eq!(kept[1].calls, ["decide b", "engine n4 ", "engine n4 "].map(str::to_string).to_vec());

        // From the first line, the first cue that makes an engine move is game 0's first.
        assert_eq!(changed_copy(&from, &to, 0).expect("a copy"), (0, 0));
    }

    #[test]
    fn a_trace_is_read_by_game_and_cue() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let game = json!({ "game": 3, "name": "g", "seed": 1, "players": ["a", "b"], "record": "{}", "floor": 0, "result": "-:limit:11", "cues": 2 });
        let cue = |n: u64, calls: Value| json!({ "game": 3, "cue": n, "seat": 0, "kind": "PLAY", "at": { "cursor": 0, "window": null }, "replies": [], "calls": calls });
        fs::write(scratch.path().join("games.jsonl"), format!("{game}\n")).expect("written");
        fs::write(
            scratch.path().join("cues.jsonl"),
            format!("{}\n{}\n", cue(0, json!(["settle"])), cue(1, json!(["engine n4 ", "decide none"]))),
        )
        .expect("written");
        let trace = read(scratch.path()).expect("read");
        assert_eq!(trace.games.len(), 1);
        let (g, cues) = &trace.games[0];
        assert_eq!((g.id, g.cues, cues.len()), (3, 2, 2));
        assert_eq!(cues[1].calls, vec!["engine n4 ".to_string(), "decide none".to_string()]);
        assert_eq!(cues[1].door.get("kind"), Some(&json!("PLAY")));

        // Only a game a player at Strong plays is counted at Strong.
        assert_eq!(strong(&trace), (0, 0));
        let strong_game = json!({ "game": 3, "name": "g", "seed": 1, "players": [STRONG, "greedy"], "record": "{}", "floor": 0, "result": "-:limit:11", "cues": 2 });
        fs::write(scratch.path().join("games.jsonl"), format!("{strong_game}\n")).expect("written");
        assert_eq!(strong(&read(scratch.path()).expect("read")), (1, 1));

        // A cue out of order is refused.
        fs::write(scratch.path().join("cues.jsonl"), format!("{}\n", cue(1, json!([])))).expect("written");
        assert!(read(scratch.path()).is_err_and(|e| e.contains("cue 1 of game 3")));
    }
}
