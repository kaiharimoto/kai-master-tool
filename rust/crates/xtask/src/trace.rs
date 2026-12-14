//! `cargo xtask trace-gate`: the duel physics prototype against Kotlin's engine trace.
//!
//! `EngineTraceTest` in `app/core` walks the reference table and writes each engine move with the table's hash
//! after it (`trace.jsonl`) and what it counted (`kotlin.txt`). `tools/perf/duel-physics` replays the moves and
//! fails when a table's hash differs. This command runs the prototype with the plan's own command line
//! (`docs/perf/RUST-PLAN.md`) and adds what makes its green mean something:
//!
//! - the prototype replayed as many moves and actions as Kotlin wrote, and as many lines as the trace holds;
//! - no fewer than the floors, so a trace of nothing cannot pass;
//! - a trace with one hash changed is refused, so the comparison is known to compare.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::args::{Args, Takes};
use crate::repository;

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

/// Runs the prototype on a trace: whether it passed, and the line it counted on.
fn prototype(trace: &Path) -> Result<(bool, String), String> {
    let manifest = repository().join("tools/perf/duel-physics/Cargo.toml");
    let output = Command::new(env!("CARGO"))
        .args(["run", "--release", "--locked", "--manifest-path"])
        .arg(&manifest)
        .arg("--")
        .arg(trace)
        .arg("0")
        .output()
        .map_err(|e| format!("the prototype did not start: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let counted = stdout.lines().find(|line| line.starts_with("moves ")).unwrap_or_default().to_string();
    if counted.is_empty() {
        return Err(format!(
            "the prototype printed no count for {}:\n{}{}",
            trace.display(),
            stdout,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok((output.status.success(), counted))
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

    let (passed, counted) = prototype(&trace)?;
    let (moves, actions, differing) = match numbers(&counted).as_slice() {
        [moves, actions, differing] => (*moves, *actions, *differing),
        _ => return Err(format!("the prototype's count is not three numbers: {counted:?}")),
    };
    println!("Kotlin:    moves {kotlin_moves}, actions {kotlin_actions}, trace lines {lines}");
    println!("prototype: {counted}");

    let mut wrong = Vec::new();
    if !passed {
        wrong.push("the prototype failed".to_string());
    }
    if differing != 0 {
        wrong.push(format!("{differing} tables differ from Kotlin's"));
    }
    if moves != kotlin_moves || actions != kotlin_actions {
        wrong.push(format!("the prototype replayed {moves} moves and {actions} actions, and Kotlin wrote {kotlin_moves} and {kotlin_actions}"));
    }
    if lines != kotlin_moves {
        wrong.push(format!("the trace holds {lines} lines for Kotlin's {kotlin_moves} moves"));
    }
    if kotlin_moves < min_moves || kotlin_actions < min_actions {
        wrong.push(format!("the trace is {kotlin_moves} moves and {kotlin_actions} actions, under the floor of {min_moves} and {min_actions}"));
    }
    if !wrong.is_empty() {
        return Err(format!("the engine trace gate failed:\n  {}", wrong.join("\n  ")));
    }

    // The negative control: one hash changed, and the prototype must say so.
    let scratch = tempfile::tempdir().map_err(|e| format!("no scratch folder: {e}"))?;
    let changed = scratch.path().join("trace-changed.jsonl");
    let at = changed_copy(&trace, &changed)?;
    let (passed, counted) = prototype(&changed)?;
    let noticed = numbers(&counted).get(2).copied().unwrap_or(0);
    if passed || noticed == 0 {
        return Err(format!("the prototype passed a trace whose move {at} had its hash changed: {counted:?}"));
    }
    println!(
        "negative control: the hash of move {at} changed, and the prototype refused the trace ({noticed} differing)"
    );
    println!("engine trace gate: {moves} moves, {actions} actions, 0 differing");
    Ok(())
}
