//! `cargo xtask mutants`: every wrong port a lane lists, built and held to failing that lane.
//!
//! The list is `neue_lanes::mutants::all()`. Each is one replacement in the ported code. The workspace is copied
//! to `target/mutants/src` once; for each mutant the text is changed there, the copy is built, and its own
//! `xtask parity --lane <its lane>` is run on the real fixtures. The mutant is caught when that lane reports a
//! difference. Only its own lane decides, so only its own lane is run; the unchanged copy is held, before and after,
//! to every lane the chosen mutants name. The negative controls hold the comparison, and `xtask parity` runs them.
//!
//! What fails this command:
//!
//! - a mutant that **survives**: the lane has no case that tells the wrong port from the right one. The fix is a
//!   case in the Kotlin exporter, never the mutant's removal;
//! - a mutant whose text is **not there** exactly once, or that **does not build**: the list has gone stale against
//!   the code, and a stale mutant checks nothing;
//! - the **unchanged** copy failing, which would make every "caught" below meaningless.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use neue_lanes::LANES;
use neue_lanes::mutants::{self, Mutant};
use neue_parity::{DIR_ENV, committed_dir};

use crate::args::{Args, Takes};
use crate::repository;

/// Copies the workspace's sources: everything but what is built from them.
fn copy_sources(from: &Path, to: &Path, top: bool) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("cannot make {}: {e}", to.display()))?;
    for entry in fs::read_dir(from).map_err(|e| format!("cannot list {}: {e}", from.display()))? {
        let entry = entry.map_err(|e| format!("cannot list {}: {e}", from.display()))?;
        let name = entry.file_name();
        if top && (name == "target" || name == "trials") {
            continue;
        }
        let (source, target) = (entry.path(), to.join(&name));
        if entry.file_type().map_err(|e| format!("cannot read {}: {e}", source.display()))?.is_dir() {
            copy_sources(&source, &target, false)?;
        } else {
            fs::copy(&source, &target).map_err(|e| format!("cannot copy {}: {e}", source.display()))?;
        }
    }
    Ok(())
}

/// What a copy's `xtask parity` said.
struct Run {
    passed: bool,
    said: String,
}

/// Builds the copy and runs its parity command on the real fixtures, for the lanes named (comma-separated). `Err` when
/// it does not build.
fn parity(copy: &Path, target: &Path, fixtures: &Path, lanes: &str) -> Result<Run, String> {
    let build = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--locked", "--package", "xtask"])
        .current_dir(copy)
        .env("CARGO_TARGET_DIR", target)
        .output()
        .map_err(|e| format!("cargo did not start: {e}"))?;
    if !build.status.success() {
        return Err(String::from_utf8_lossy(&build.stderr).into_owned());
    }
    let program = target.join("debug").join(format!("xtask{}", std::env::consts::EXE_SUFFIX));
    let run = Command::new(&program)
        .args(["parity", "--lane", lanes])
        .env(DIR_ENV, fixtures)
        .output()
        .map_err(|e| format!("{} did not start: {e}", program.display()))?;
    let said = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    Ok(Run { passed: run.status.success(), said })
}

/// The mutant's file in the copy, changed. Returns the file and what it held, to put back.
fn apply(copy: &Path, mutant: &Mutant) -> Result<(PathBuf, String), String> {
    let file = copy.join(mutant.file);
    let original = fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", mutant.file))?;
    match original.matches(mutant.from).count() {
        1 => {}
        0 => return Err(format!("{} no longer holds {:?}", mutant.file, mutant.from)),
        several => {
            return Err(format!(
                "{} holds {:?} {several} times: the mutant must name one place",
                mutant.file, mutant.from
            ));
        }
    }
    fs::write(&file, original.replacen(mutant.from, mutant.to, 1))
        .map_err(|e| format!("cannot write {}: {e}", mutant.file))?;
    Ok((file, original))
}

/// Whether the run failed because the mutant's own lane differed.
fn caught(run: &Run, mutant: &Mutant) -> bool {
    !run.passed
        && run
            .said
            .lines()
            .any(|line| line.starts_with(&format!("lane {}: ", mutant.lane)) && line.ends_with("cases differ"))
}

/// `--shard i/n`: the i-th of n shares, counted from 1, as the pair (i - 1, n).
fn shard(given: Option<&str>) -> Result<(usize, usize), String> {
    let Some(text) = given else { return Ok((0, 1)) };
    let wrong = || format!("mutants: --shard takes i/n with 1 <= i <= n, not {text:?}");
    let (i, n) = text.split_once('/').ok_or_else(wrong)?;
    let (i, n): (usize, usize) = (i.parse().map_err(|_| wrong())?, n.parse().map_err(|_| wrong())?);
    if i == 0 || i > n {
        return Err(wrong());
    }
    Ok((i - 1, n))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("mutants", args, &[("--lane", Takes::One), ("--shard", Takes::One)])?;
    let only = args.one("--lane");
    // Every n-th wrong port from the i-th, so each share holds some of every lane and the shares together hold all.
    let (share, shares) = shard(args.one("--shard"))?;
    if let Some(lane) = only
        && !LANES.iter().any(|known| known.name == lane)
    {
        return Err(format!("mutants: there is no lane {lane:?}"));
    }
    let rust = repository().join("rust");
    let fixtures =
        fs::canonicalize(committed_dir()).map_err(|e| format!("the committed fixtures cannot be found: {e}"))?;
    let work = rust.join("target").join("mutants");
    let (copy, target) = (work.join("src"), work.join("target"));
    if copy.exists() {
        fs::remove_dir_all(&copy).map_err(|e| format!("cannot clear {}: {e}", copy.display()))?;
    }
    copy_sources(&rust, &copy, true)?;

    let chosen: Vec<&Mutant> = mutants::all()
        .filter(|mutant| only.is_none_or(|lane| lane == mutant.lane))
        .enumerate()
        .filter(|(index, _)| index % shares == share)
        .map(|(_, mutant)| mutant)
        .collect();
    if chosen.is_empty() {
        return Err("no mutant was chosen".to_string());
    }
    let lanes: BTreeSet<&str> = chosen.iter().map(|mutant| mutant.lane).collect();
    let named = lanes.iter().copied().collect::<Vec<_>>().join(",");

    let unchanged =
        parity(&copy, &target, &fixtures, &named).map_err(|e| format!("the unchanged copy does not build:\n{e}"))?;
    if !unchanged.passed {
        return Err(format!("the unchanged copy fails parity, so no mutant can be judged:\n{}", unchanged.said));
    }
    let mut wrong = Vec::new();
    for mutant in &chosen {
        let (file, original) = apply(&copy, mutant).map_err(|e| format!("a stale mutant ({}): {e}", mutant.what))?;
        let outcome = parity(&copy, &target, &fixtures, mutant.lane);
        fs::write(&file, original).map_err(|e| format!("cannot put {} back: {e}", mutant.file))?;
        match outcome {
            Err(errors) => wrong
                .push(format!("{} · {}: it does not build, so it checks nothing\n{errors}", mutant.lane, mutant.what)),
            Ok(run) if caught(&run, mutant) => println!("  caught    {:<18} {}", mutant.lane, mutant.what),
            Ok(run) => {
                println!("  SURVIVED  {:<18} {}", mutant.lane, mutant.what);
                let first = run.said.lines().find(|line| line.starts_with("lane ")).unwrap_or("no lane differed");
                wrong.push(format!("{} · {}: the lane did not catch it ({first})", mutant.lane, mutant.what));
            }
        }
    }

    // The copy as it was must pass again: every change was put back, and nothing else moved.
    let after = parity(&copy, &target, &fixtures, &named)
        .map_err(|e| format!("the copy no longer builds once restored:\n{e}"))?;
    if !after.passed {
        return Err(format!("the restored copy fails parity:\n{}", after.said));
    }

    println!(
        "mutants: {} of {} wrong ports caught by their lanes ({} of {} lanes){}",
        chosen.len() - wrong.len(),
        chosen.len(),
        lanes.len(),
        LANES.len(),
        if shares > 1 { format!(", share {} of {shares}", share + 1) } else { String::new() }
    );
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "a lane let a wrong port through. Add the case that tells them apart to the Kotlin exporter \
             (ParityLanes.kt), write the fixtures again, and leave the mutant in:\n  {}",
            wrong.join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::shard;

    #[test]
    fn a_shard_is_one_of_n_counted_from_one() {
        assert_eq!(shard(None), Ok((0, 1)));
        assert_eq!(shard(Some("1/4")), Ok((0, 4)));
        assert_eq!(shard(Some("4/4")), Ok((3, 4)));
        for wrong in ["0/4", "5/4", "4", "a/4", "1/0", "/"] {
            assert!(shard(Some(wrong)).is_err(), "{wrong}");
        }
    }
}
