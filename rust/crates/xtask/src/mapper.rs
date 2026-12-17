//! `cargo xtask mapper-gate`: the Gameplay Mapper in `neue_core::duel::mapper` against Kotlin's, at the app's own budgets.
//!
//! The Mapper's lanes hold the port to Kotlin on deals a debug build maps in seconds: a few hands, each map cut at a few
//! hundred engine moves. `MapperTraceTest` in `app/core` makes the same lanes' cases at the budgets the app runs with:
//! each bench deck's hands mapped as the Mapper page's Run maps them (`mapper-run`), a stress run at `StressRun`'s own
//! budget (`mapper-stress`), and a puzzle solved at `PuzzleSolve`'s (`mapper-puzzle`). It writes each case as its lane
//! writes one, its input and Kotlin's answer (`cases.jsonl`), and what it counted (`kotlin.txt`).
//!
//! This command answers every case's input with that lane's own runner, as `ladder-gate` cues the search lane's players,
//! and compares the answer with Kotlin's as `cargo xtask parity` does ([`neue_parity::diff`]): the hands dealt and each
//! one's map, the counts by kind of board, the library after, the moves spent, the stress results and the puzzle's
//! answer. Then what makes its green mean something:
//!
//! - what the port's answers count is what Kotlin counted, and each lane's cases are there;
//! - no fewer than the floors, so a trace of nothing, or of maps that never reach their budget, cannot pass;
//! - for each case, a copy of the trace with that case's moves spent changed by one is refused by the comparison alone.
//!
//! It is built in release (`cargo run --release -p xtask -- mapper-gate …`): a map of 20,000 engine moves in a debug
//! build takes many times Kotlin's. The cases are answered side by side, one to a thread (`--jobs`, the system's threads
//! by default), and `--show` says how many differences to print.

use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use neue_lanes::LANES;
use neue_parity::diff;
use serde_json::Value;

use crate::args::{Args, Takes};

/// The lanes a case may be of: the Mapper's runs, its stress runs and its puzzles.
const RUN: &str = "mapper-run";
const STRESS: &str = "mapper-stress";
const PUZZLE: &str = "mapper-puzzle";

/// The fewest cases of each lane a trace may hold: a run for each of the bench's three decks, a stress run, and three
/// puzzles, two of them searched whole.
const MIN_RUNS: u64 = 3;
const MIN_STRESS: u64 = 1;
const MIN_PUZZLES: u64 = 3;
const MIN_WHOLE: u64 = 2;

/// The fewest of what the cases count. The hands are fixed by the runs' setups: 500 on each deck. The reference export
/// counts 3,873 kinds of board, 7,980 boards kept, 18,178,289 engine moves, 811 hands cut short by the budget, 60 boards
/// settled and 65 starters tested in 429,178 moves, and 217,620 moves for the puzzles, one of them its whole budget. The
/// floors leave room for a change to the Mapper that Kotlin and the port make together, and none for a trace whose maps
/// never reach their budget.
const MIN_HANDS: u64 = 1_500;
const MIN_KINDS: u64 = 3_000;
const MIN_BOARDS: u64 = 6_500;
const MIN_MOVES: u64 = 15_000_000;
const MIN_INCOMPLETE: u64 = 650;
const MIN_SETTLED: u64 = 50;
const MIN_STARTERS: u64 = 50;
const MIN_STRESS_MOVES: u64 = 350_000;
const MIN_PUZZLE_MOVES: u64 = 200_000;

/// The thread a case is answered on: room for the search's recursion (a stress line may be 160 moves deep).
const STACK: usize = 64 << 20;

/// One case Kotlin wrote: its lane, its name, its input and Kotlin's answer.
struct Case {
    line: usize,
    lane: String,
    name: String,
    input: Value,
    expect: Value,
}

fn read(folder: &Path) -> Result<Vec<Case>, String> {
    let path = folder.join("cases.jsonl");
    let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut cases = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let what = format!("cases.jsonl line {}", at + 1);
        let v: Value = serde_json::from_str(line).map_err(|e| format!("{what}: not JSON: {e}"))?;
        let word =
            |key: &str| v.get(key).and_then(Value::as_str).map(str::to_string).ok_or(format!("{what}: no {key}"));
        let part = |key: &str| v.get(key).cloned().ok_or(format!("{what}: no {key}"));
        let lane = word("lane")?;
        if ![RUN, STRESS, PUZZLE].contains(&lane.as_str()) {
            return Err(format!("{what}: {lane} is not a lane of the Mapper's this gate answers"));
        }
        cases.push(Case { line: at, lane, name: word("name")?, input: part("input")?, expect: part("expect")? });
    }
    Ok(cases)
}

/// The value at `path` in an answer, reading a part the lane packed (canonical text of at most 64 nodes) as JSON where
/// the path goes into it.
fn at(answer: &Value, path: &[&str]) -> Option<Value> {
    let mut v = answer.clone();
    for key in path {
        if let Value::String(packed) = &v {
            v = serde_json::from_str(packed).ok()?;
        }
        v = match key.parse::<usize>() {
            Ok(i) => v.get(i)?.clone(),
            Err(_) => v.get(*key)?.clone(),
        };
    }
    Some(v)
}

fn number(answer: &Value, path: &[&str]) -> u64 {
    at(answer, path).and_then(|v| v.as_u64()).unwrap_or(0)
}

fn length(answer: &Value, path: &[&str]) -> u64 {
    match at(answer, path) {
        Some(Value::Array(items)) => items.len() as u64,
        Some(Value::String(packed)) => {
            serde_json::from_str::<Value>(&packed).ok().and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0) as u64
        }
        _ => 0,
    }
}

/// What a trace holds, as `kotlin.txt` counts it, or the floors under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Counts {
    /// Cases, and of them runs, stress runs and puzzles.
    cases: u64,
    runs: u64,
    stress: u64,
    puzzles: u64,
    /// The hands the runs dealt and mapped, their distinct maps, the kinds of board they reached and the boards their
    /// libraries kept, the engine moves their maps spent, and the hands whose map the budget cut short.
    hands: u64,
    parts: u64,
    kinds: u64,
    boards: u64,
    moves: u64,
    incomplete: u64,
    /// The stress runs' boards settled and starters tested, and their engine moves.
    settled: u64,
    starters: u64,
    stress_moves: u64,
    /// The puzzles' engine moves, and how many were searched whole.
    puzzle_moves: u64,
    whole: u64,
}

/// What one answer counts, by its lane: the same reading of Kotlin's answer and the port's.
fn counted(lane: &str, answer: &Value) -> Counts {
    let mut c = Counts { cases: 1, ..Counts::default() };
    match lane {
        RUN => {
            c.runs = 1;
            for i in 0..length(answer, &["runs"]) {
                let run = i.to_string();
                let run = run.as_str();
                c.hands += number(answer, &["runs", run, "run", "hands"]);
                c.parts += length(answer, &["runs", run, "run", "parts"]);
                c.kinds += length(answer, &["runs", run, "run", "traits"]);
                c.boards += length(answer, &["runs", run, "library", "boards"]);
                c.moves += number(answer, &["runs", run, "run", "moves"]);
                c.incomplete += number(answer, &["runs", run, "run", "incomplete"]);
            }
        }
        STRESS => {
            c.stress = 1;
            c.settled = number(answer, &["counts", "2"]);
            c.starters = length(answer, &["hands"]);
            c.stress_moves = number(answer, &["moves"]);
        }
        _ => {
            c.puzzles = 1;
            c.puzzle_moves = number(answer, &["answer", "moves"]);
            c.whole = u64::from(at(answer, &["answer", "complete"]) == Some(Value::Bool(true)));
        }
    }
    c
}

fn sum(all: impl Iterator<Item = Counts>) -> Counts {
    all.fold(Counts::default(), |a, b| Counts {
        cases: a.cases + b.cases,
        runs: a.runs + b.runs,
        stress: a.stress + b.stress,
        puzzles: a.puzzles + b.puzzles,
        hands: a.hands + b.hands,
        parts: a.parts + b.parts,
        kinds: a.kinds + b.kinds,
        boards: a.boards + b.boards,
        moves: a.moves + b.moves,
        incomplete: a.incomplete + b.incomplete,
        settled: a.settled + b.settled,
        starters: a.starters + b.starters,
        stress_moves: a.stress_moves + b.stress_moves,
        puzzle_moves: a.puzzle_moves + b.puzzle_moves,
        whole: a.whole + b.whole,
    })
}

/// The whole numbers in a line, in order.
fn numbers(line: &str) -> Vec<u64> {
    line.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// `kotlin.txt`'s counts, its first line, in [`Counts`]' order of the fields after `cases`:
/// `cases C (runs R, stress S, puzzles P), hands H, parts A, kinds K, boards B, moves M, incomplete I, settled T,
/// starters N, stress moves X, puzzle moves Y, whole W`.
fn kotlin_counts(folder: &Path) -> Result<Counts, String> {
    let kotlin = fs::read_to_string(folder.join("kotlin.txt"))
        .map_err(|e| format!("cannot read kotlin.txt in {}: {e}", folder.display()))?;
    let first = kotlin.lines().next().unwrap_or_default();
    for line in kotlin.lines().skip(1).take(8) {
        println!("Kotlin: {line}");
    }
    let n = numbers(first);
    if !first.starts_with("cases ") || n.len() != 15 {
        return Err(format!("kotlin.txt does not begin with its counts: {first:?}"));
    }
    Ok(Counts {
        cases: n[0],
        runs: n[1],
        stress: n[2],
        puzzles: n[3],
        hands: n[4],
        parts: n[5],
        kinds: n[6],
        boards: n[7],
        moves: n[8],
        incomplete: n[9],
        settled: n[10],
        starters: n[11],
        stress_moves: n[12],
        puzzle_moves: n[13],
        whole: n[14],
    })
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_string()))
        .unwrap_or_else(|| "a panic".to_string())
}

/// What the port answered to one case, and how long it took.
struct Answered {
    answer: Value,
    millis: u128,
}

/// Every case answered by its lane's runner, `jobs` at a time.
fn answer_all(cases: &[Case], jobs: usize) -> Result<Vec<Result<Answered, String>>, String> {
    let runners: Vec<fn(&Value) -> Value> = cases
        .iter()
        .map(|c| LANES.iter().find(|l| l.name == c.lane).map(|l| l.answer).ok_or(format!("no {} lane", c.lane)))
        .collect::<Result<_, _>>()?;
    let next = AtomicUsize::new(0);
    let made: Vec<Mutex<Option<Result<Answered, String>>>> = cases.iter().map(|_| Mutex::new(None)).collect();
    thread::scope(|scope| -> Result<(), String> {
        let mut workers = Vec::new();
        for _ in 0..jobs.clamp(1, cases.len().max(1)) {
            let worker = thread::Builder::new().stack_size(STACK).spawn_scoped(scope, || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let (Some(case), Some(answer)) = (cases.get(i), runners.get(i)) else { break };
                    let started = Instant::now();
                    let r = panic::catch_unwind(AssertUnwindSafe(|| answer(&case.input)))
                        .map(|answer| Answered { answer, millis: started.elapsed().as_millis() })
                        .map_err(|p| format!("the port panicked: {}", panic_text(p.as_ref())));
                    match &r {
                        Ok(a) => println!("  {} ({}): answered in {} ms", case.name, case.lane, a.millis),
                        Err(why) => println!("  {} ({}): {why}", case.name, case.lane),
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
    made.into_iter()
        .map(|m| m.into_inner().expect("no worker holds it").ok_or_else(|| "a case not answered".to_string()))
        .collect()
}

/// What comparing the port's answers with a trace came to.
struct Judged {
    /// Cases whose answer was not Kotlin's, or that the port could not answer.
    differing: u64,
    first: Vec<String>,
    /// What the port's answers count.
    port: Counts,
}

fn judge(cases: &[Case], answers: &[Result<Answered, String>], show: usize) -> Judged {
    let mut out = Judged { differing: 0, first: Vec::new(), port: Counts::default() };
    let mut counts = Vec::new();
    for (case, answered) in cases.iter().zip(answers) {
        match answered {
            Ok(a) => {
                counts.push(counted(&case.lane, &a.answer));
                let differences = diff(&case.expect, &a.answer);
                if !differences.is_empty() {
                    out.differing += 1;
                    for d in differences.iter().take(show.saturating_sub(out.first.len())) {
                        out.first.push(format!("{} (cases.jsonl line {}): {d}", case.name, case.line + 1));
                    }
                }
            }
            Err(why) => {
                out.differing += 1;
                out.first.push(format!("{} (cases.jsonl line {}): {why}", case.name, case.line + 1));
            }
        }
    }
    out.port = sum(counts.into_iter());
    out
}

/// Everything wrong with a replay: an answer not Kotlin's, a count not Kotlin's, a trace under the floors.
fn wrongs(cases: &[Case], judged: &Judged, kotlin: Counts, floors: Counts) -> Vec<String> {
    let mut wrong = Vec::new();
    if judged.differing != 0 {
        wrong.push(format!("{} cases' answers differ from Kotlin's", judged.differing));
    }
    let traced = sum(cases.iter().map(|c| counted(&c.lane, &c.expect)));
    if traced != kotlin {
        wrong.push(format!("the trace's answers count {traced:?}, and Kotlin counted {kotlin:?}"));
    }
    if judged.differing == 0 && judged.port != kotlin {
        wrong.push(format!("the port's answers count {:?}, and Kotlin counted {kotlin:?}", judged.port));
    }
    let under: Vec<String> = [
        ("runs", kotlin.runs, floors.runs),
        ("stress runs", kotlin.stress, floors.stress),
        ("puzzles", kotlin.puzzles, floors.puzzles),
        ("puzzles searched whole", kotlin.whole, floors.whole),
        ("hands", kotlin.hands, floors.hands),
        ("kinds of board", kotlin.kinds, floors.kinds),
        ("boards", kotlin.boards, floors.boards),
        ("moves", kotlin.moves, floors.moves),
        ("hands cut short", kotlin.incomplete, floors.incomplete),
        ("boards settled", kotlin.settled, floors.settled),
        ("starters tested", kotlin.starters, floors.starters),
        ("stress moves", kotlin.stress_moves, floors.stress_moves),
        ("puzzle moves", kotlin.puzzle_moves, floors.puzzle_moves),
    ]
    .iter()
    .filter(|(_, n, floor)| n < floor)
    .map(|(what, n, floor)| format!("{n} {what}, under the floor of {floor}"))
    .collect();
    if !under.is_empty() {
        wrong.push(format!("the trace is too small: {}", under.join(", ")));
    }
    wrong
}

/// Where each lane's answer keeps the moves it spent: a run's first run, a stress run's total, a puzzle's answer.
fn moves_path(lane: &str) -> &'static [&'static str] {
    match lane {
        RUN => &["runs", "0", "run", "moves"],
        STRESS => &["moves"],
        _ => &["answer", "moves"],
    }
}

/// A copy of the trace with case `which`'s moves spent changed by one, read back as the gate reads a trace. The change
/// is made where the answer holds the number as a number: a path into a packed part is refused, since repacking it
/// could change the text for another reason.
fn changed_copy(folder: &Path, target: &Path, which: usize) -> Result<(String, u64), String> {
    let path = folder.join("cases.jsonl");
    let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut out = String::with_capacity(text.len() + 2);
    let mut changed = None;
    for (i, line) in text.lines().enumerate() {
        if i != which {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let mut v: Value = serde_json::from_str(line).map_err(|e| format!("cases.jsonl line {}: {e}", i + 1))?;
        let lane = v.get("lane").and_then(Value::as_str).unwrap_or_default().to_string();
        let mut at = v.get_mut("expect").ok_or("no expect")?;
        for key in moves_path(&lane) {
            at = match key.parse::<usize>() {
                Ok(n) => at.get_mut(n),
                Err(_) => at.get_mut(*key),
            }
            .ok_or_else(|| format!("case {which}'s answer has no {} as a number", moves_path(&lane).join(".")))?;
        }
        let was =
            at.as_u64().ok_or_else(|| format!("case {which}'s {} is not a number", moves_path(&lane).join(".")))?;
        *at = Value::from(was + 1);
        changed = Some((lane, was));
        out.push_str(&v.to_string());
        out.push('\n');
    }
    let (lane, was) = changed.ok_or_else(|| format!("no case {which}"))?;
    fs::create_dir_all(target).map_err(|e| format!("cannot make {}: {e}", target.display()))?;
    fs::write(target.join("cases.jsonl"), out).map_err(|e| format!("cannot write the changed cases: {e}"))?;
    Ok((lane, was))
}

/// The negative controls: each case's moves spent changed by one in a copy, which the comparison alone must refuse,
/// and every other case still Kotlin's.
fn controls(folder: &Path, cases: &[Case], answers: &[Result<Answered, String>]) -> Result<(), String> {
    let scratch = tempfile::tempdir().map_err(|e| format!("no scratch folder: {e}"))?;
    for (i, case) in cases.iter().enumerate() {
        let target = scratch.path().join(i.to_string());
        let (lane, was) = changed_copy(folder, &target, i)?;
        let copy = read(&target)?;
        let control = judge(&copy, answers, 0);
        if control.differing != 1 {
            return Err(format!(
                "a copy with the moves case {i} spent ({}, {lane}) changed from {was} was judged with {} cases differing, \
                 not 1",
                case.name, control.differing
            ));
        }
        println!(
            "negative control: the moves case {i} spent ({}) changed from {was} to {}, and the comparison refused it",
            case.name,
            was + 1
        );
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read(
        "mapper-gate",
        args,
        &[
            ("--trace", Takes::One),
            ("--min-hands", Takes::One),
            ("--min-moves", Takes::One),
            ("--jobs", Takes::One),
            ("--show", Takes::One),
        ],
    )?;
    let folder = PathBuf::from(args.one("--trace").ok_or("mapper-gate needs --trace <folder>")?);
    let number = |name: &str, default: u64| -> Result<u64, String> {
        match args.one(name) {
            Some(text) => text.parse().map_err(|_| format!("{name} is not a number")),
            None => Ok(default),
        }
    };
    let floors = Counts {
        runs: MIN_RUNS,
        stress: MIN_STRESS,
        puzzles: MIN_PUZZLES,
        hands: number("--min-hands", MIN_HANDS)?,
        kinds: MIN_KINDS,
        boards: MIN_BOARDS,
        moves: number("--min-moves", MIN_MOVES)?,
        incomplete: MIN_INCOMPLETE,
        settled: MIN_SETTLED,
        starters: MIN_STARTERS,
        stress_moves: MIN_STRESS_MOVES,
        puzzle_moves: MIN_PUZZLE_MOVES,
        whole: MIN_WHOLE,
        ..Counts::default()
    };
    let threads = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get) as u64;
    let jobs = usize::try_from(number("--jobs", threads)?.max(1)).map_err(|_| "--jobs is too many")?;
    let show = usize::try_from(number("--show", 5)?).map_err(|_| "--show is too many")?;
    if cfg!(debug_assertions) {
        println!(
            "mapper-gate: a debug build; the gate is built in release (cargo run --release -p xtask -- mapper-gate)"
        );
    }

    let kotlin = kotlin_counts(&folder)?;
    let cases = read(&folder)?;
    let started = Instant::now();
    let answers = answer_all(&cases, jobs)?;
    let seconds = started.elapsed().as_secs_f64();
    let judged = judge(&cases, &answers, show);
    let say = |c: &Counts| {
        format!(
            "cases {} (runs {}, stress {}, puzzles {}), hands {}, maps {}, kinds {}, boards {}, moves {}, cut short {}; \
             stress: settled {}, starters {}, moves {}; puzzles: moves {}, searched whole {}",
            c.cases,
            c.runs,
            c.stress,
            c.puzzles,
            c.hands,
            c.parts,
            c.kinds,
            c.boards,
            c.moves,
            c.incomplete,
            c.settled,
            c.starters,
            c.stress_moves,
            c.puzzle_moves,
            c.whole
        )
    };
    println!("Kotlin:    {}", say(&kotlin));
    println!(
        "neue-core: {}; cases not as Kotlin's: {} ({seconds:.1} s on {jobs} threads)",
        say(&judged.port),
        judged.differing
    );
    for line in &judged.first {
        println!("  {line}");
    }
    let wrong = wrongs(&cases, &judged, kotlin, floors);
    if !wrong.is_empty() {
        return Err(format!("the Mapper gate failed:\n  {}", wrong.join("\n  ")));
    }

    controls(&folder, &cases, &answers)?;
    println!(
        "Mapper gate: {} cases, {} hands, {} boards and {} engine moves, every answer Kotlin's",
        kotlin.cases, kotlin.hands, kotlin.boards, kotlin.moves
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_path_goes_into_a_packed_part() {
        let answer = json!({ "runs": [{ "run": "{\"hands\":3,\"moves\":40,\"parts\":[\"a\",\"b\"]}", "library": { "boards": ["[1,2]", "x"] } }] });
        assert_eq!(number(&answer, &["runs", "0", "run", "hands"]), 3);
        assert_eq!(length(&answer, &["runs", "0", "run", "parts"]), 2);
        assert_eq!(length(&answer, &["runs", "0", "library", "boards"]), 2);
        assert_eq!(number(&answer, &["runs", "1", "run", "hands"]), 0);
        let counts = counted(RUN, &answer);
        assert_eq!((counts.runs, counts.hands, counts.parts, counts.boards, counts.moves), (1, 3, 2, 2, 40));
    }

    #[test]
    fn each_lane_counts_its_own() {
        let stress = json!({ "counts": [60, 50, 48], "hands": [{}, {}, {}], "moves": 7000 });
        let c = counted(STRESS, &stress);
        assert_eq!((c.stress, c.settled, c.starters, c.stress_moves, c.runs), (1, 48, 3, 7000, 0));
        let puzzle = json!({ "answer": { "moves": 200_000, "complete": false }, "verdict": "UNKNOWN" });
        let c = counted(PUZZLE, &puzzle);
        assert_eq!((c.puzzles, c.puzzle_moves, c.whole), (1, 200_000, 0));
        assert_eq!(counted(PUZZLE, &json!({ "answer": null })).puzzle_moves, 0);
    }

    #[test]
    fn kotlin_counts_are_read_in_order() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let first = "cases 5 (runs 3, stress 1, puzzles 1), hands 300, maps 290, kinds 400, boards 500, moves 5000000, \
                     cut short 120, settled 50, starters 15, stress moves 7000, puzzle moves 200000, searched whole 1";
        fs::write(scratch.path().join("kotlin.txt"), format!("{first}\nmore\n")).expect("written");
        let k = kotlin_counts(scratch.path()).expect("read");
        assert_eq!((k.cases, k.runs, k.stress, k.puzzles, k.hands, k.parts), (5, 3, 1, 1, 300, 290));
        assert_eq!((k.kinds, k.boards, k.moves, k.incomplete), (400, 500, 5_000_000, 120));
        assert_eq!((k.settled, k.starters, k.stress_moves, k.puzzle_moves, k.whole), (50, 15, 7000, 200_000, 1));
        fs::write(scratch.path().join("kotlin.txt"), "games 1\n").expect("written");
        assert!(kotlin_counts(scratch.path()).is_err());
    }

    #[test]
    fn the_control_changes_one_case_by_one_move() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let (from, to) = (scratch.path().join("from"), scratch.path().join("to"));
        fs::create_dir_all(&from).expect("a folder");
        let run = json!({ "lane": RUN, "name": "r", "input": {}, "expect": { "runs": [{ "run": { "moves": 41 } }] } });
        let puzzle = json!({ "lane": PUZZLE, "name": "p", "input": {}, "expect": { "answer": { "moves": 9 } } });
        let packed =
            json!({ "lane": RUN, "name": "q", "input": {}, "expect": { "runs": ["{\"run\":{\"moves\":3}}"] } });
        fs::write(from.join("cases.jsonl"), format!("{run}\n{puzzle}\n{packed}\n")).expect("written");
        assert_eq!(changed_copy(&from, &to, 1).expect("a copy"), (PUZZLE.to_string(), 9));
        let copy = read(&to).expect("the copy reads");
        assert_eq!(copy.len(), 3);
        assert_eq!(copy[1].expect, json!({ "answer": { "moves": 10 } }));
        assert_eq!(copy[0].expect, run["expect"]);
        assert_eq!(changed_copy(&from, &to, 0).expect("a copy"), (RUN.to_string(), 41));
        // A number inside a packed part is not changed by repacking it.
        assert!(changed_copy(&from, &to, 2).is_err());
        assert!(changed_copy(&from, &to, 3).is_err());
    }

    #[test]
    fn a_case_of_another_lane_is_refused() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let other = json!({ "lane": "search-ladder", "name": "x", "input": {}, "expect": {} });
        fs::write(scratch.path().join("cases.jsonl"), format!("{other}\n")).expect("written");
        assert!(read(scratch.path()).is_err_and(|e| e.contains("search-ladder")));
    }
}
