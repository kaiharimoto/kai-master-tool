//! `cargo xtask parity`: the port against Kotlin's answers.

use std::path::PathBuf;

use neue_lanes::{LANES, controls, run_all, run_lanes};
use neue_parity::{committed_dir, compare_dirs, dir, read_manifest, rewrite};

use crate::args::{Args, Takes};

/// How a fresh export is written.
const HOW: &str = "cd app && NEUE_PARITY_OUT=<a new folder> ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun";

/// How random inputs are written, the first and the last of each kind given.
const STIR: &str = "cd app && NEUE_PARITY_STIR=0-399 NEUE_PARITY_OUT=<a new folder> ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest' --rerun";

/// Runs every lane and the negative controls, on the committed fixtures or on a fresh export.
///
/// With `--fresh <folder>`, the folder is a fresh export from the Kotlin tree (`NEUE_PARITY_OUT`). It is first
/// compared with the committed fixtures, so a Kotlin change that moved an answer without its fixtures fails here,
/// and then the lanes are answered from it, so the port is held to what Kotlin answers at this commit.
///
/// With `--lane <name>[,<name>…]`, only those lanes are answered and the negative controls are not run: what a wrong
/// port is judged by (`cargo xtask mutants`). The controls hold the comparison itself, which every other run checks.
///
/// With `--write` beside `--lane`, those lanes' answers are written anew from the Rust code where they differ: what was meant
/// to change. Only once the Kotlin app is gone: until then it alone writes them.
///
/// With `--stirred <folder>`, the folder holds Kotlin's answers on random inputs (`ParityStir`, `NEUE_PARITY_STIR`), of
/// the lanes that read other people's words. Those lanes alone are answered, and nothing in it is a committed fixture.
pub fn run(args: &[String]) -> Result<(), String> {
    let known =
        [("--fresh", Takes::One), ("--lane", Takes::One), ("--stirred", Takes::One), ("--write", Takes::Nothing)];
    let args = Args::read("parity", args, &known)?;
    if args.has("--write") {
        return written(args.one("--lane"));
    }
    if let Some(given) = args.one("--stirred") {
        if args.one("--fresh").is_some() || args.one("--lane").is_some() {
            return Err(
                "parity: --stirred answers one folder of random inputs, and takes nothing beside it".to_string()
            );
        }
        let folder = crate::fresh(given, &committed_dir(), STIR)?;
        let whole = |e| format!("the random inputs in {} are not whole: {e}", folder.display());
        let manifest = read_manifest(&folder).map_err(whole)?;
        let lanes: Vec<&str> = manifest.lanes.keys().map(String::as_str).collect();
        let report = run_lanes(&folder, Some(&lanes)).map_err(whole)?;
        println!("random inputs: {}", report.summary());
        return if report.passed() { Ok(()) } else { Err(report.failures()) };
    }
    if let Some(names) = args.one("--lane") {
        if args.one("--fresh").is_some() {
            return Err("parity: --lane runs some lanes of the committed fixtures, not a fresh export".to_string());
        }
        let only: Vec<&str> = names.split(',').filter(|name| !name.is_empty()).collect();
        if only.is_empty() {
            return Err("parity: --lane needs at least one lane's name".to_string());
        }
        let folder = dir();
        println!("fixtures: {}", folder.display());
        let report = run_lanes(&folder, Some(&only))
            .map_err(|e| format!("the fixtures in {} are not whole: {e}", folder.display()))?;
        println!("{}", report.summary());
        return if report.passed() { Ok(()) } else { Err(report.failures()) };
    }
    let committed = committed_dir();
    let fresh: Option<PathBuf> = args.one("--fresh").map(|given| crate::fresh(given, &committed, HOW)).transpose()?;
    let folder = match &fresh {
        Some(fresh) => {
            let differences =
                compare_dirs(fresh, &committed).map_err(|e| format!("the fixtures are not whole: {e}"))?;
            if !differences.is_empty() {
                return Err(format!(
                    "Kotlin's answers at this commit are not the committed fixtures:\n  {}\n\
                     Write the fixtures again, port the change to rust/ and commit all three together (docs/rust/R0.md).",
                    differences.join("\n  ")
                ));
            }
            println!("fresh export: the same as the committed fixtures");
            fresh.clone()
        }
        // The committed fixtures, or the folder `NEUE_PARITY_FIXTURES` names (the mutants' copies read the real one).
        None => dir(),
    };
    println!("fixtures: {}", folder.display());

    let report = run_all(&folder).map_err(|e| format!("the fixtures in {} are not whole: {e}", folder.display()))?;
    println!("{}", report.summary());
    for outcome in &report.outcomes {
        println!("  {:<18} {:>5} cases", outcome.lane, outcome.compared);
    }
    if !report.passed() {
        return Err(report.failures());
    }

    let scratch = tempfile::tempdir().map_err(|e| format!("no scratch folder: {e}"))?;
    let control = controls(&folder, scratch.path()).map_err(|e| format!("the negative controls did not run: {e}"))?;
    println!("{}", control.summary());
    if !control.passed() {
        return Err(format!("the comparison missed a changed answer:\n  {}", control.missed.join("\n  ")));
    }
    Ok(())
}

/// Where Kotlin's own exporter stands while there is one.
const EXPORTER: &str = "app/core/src/jvmTest/kotlin/com/kaiharimoto/mastertool/core/parity/ParityFixturesTest.kt";

/// How many kinds of change are said of a lane.
const KINDS: usize = 30;

/// `--write`: the answers of the lanes `names` written from the code as it is, and what changed said.
fn written(names: Option<&str>) -> Result<(), String> {
    if crate::repository().join(EXPORTER).exists() {
        return Err(
            "parity: --write is for when the Kotlin app is gone. While it is here it writes the answers (docs/rust/R0.md)"
                .to_string(),
        );
    }
    let names =
        names.ok_or("parity: --write needs --lane and the lanes' names: a change is meant for some, never for all")?;
    for name in names.split(',').filter(|name| !name.is_empty()) {
        let lane = LANES.iter().find(|lane| lane.name == name).ok_or_else(|| format!("there is no lane {name}"))?;
        let written = rewrite(&committed_dir(), name, &lane.answer).map_err(|e| format!("lane {name}: {e}"))?;
        println!("{name}: {} answers written", written.cases.len());
        for (kind, cases) in written.kinds.iter().take(KINDS) {
            println!("  {cases:>5} \u{d7} {kind}");
        }
        if written.kinds.len() > KINDS {
            println!("  and {} more kinds of change", written.kinds.len() - KINDS);
        }
    }
    println!("Each kind of change above is something the app does differently now. One you did not mean is a fault.");
    Ok(())
}
