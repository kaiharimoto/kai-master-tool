//! `cargo xtask mutants`: every wrong port a lane lists, built and held to failing that lane.
//!
//! The list is `neue_lanes::mutants::all()`. Each is one replacement in the ported code. The workspace is copied
//! to `target/mutants/src`, and there every wrong port that stands in a function is put behind a switch, so that one
//! build holds them all (`switched.rs`). Each is then switched on in a run of its own, `xtask parity --lane <its lane>`
//! on the real fixtures, some side by side. The few that cannot be switched (a constant, a `const fn`) are built one at
//! a time. A mutant is caught when its lane reports a difference. Only its own lane decides, so only its own lane is
//! run; each build with none switched on is held to every lane the chosen mutants name. The negative controls hold the
//! comparison, and `xtask parity` runs them.
//!
//! What fails this command:
//!
//! - a mutant that **survives**: the lane has no case that tells the wrong port from the right one. The fix is a
//!   case in the Kotlin exporter, never the mutant's removal;
//! - a mutant whose text is **not there** exactly once, or that **does not build**: the list has gone stale against
//!   the code, and a stale mutant checks nothing;
//! - the **unchanged** copy failing, which would make every "caught" below meaningless.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use neue_lanes::LANES;
use neue_lanes::mutants::{self, Mutant};
use neue_parity::{DIR_ENV, committed_dir};

use crate::args::{Args, Takes};
use crate::repository;
use crate::switched::{self, Change, SWITCH, Source};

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

/// The copy, where it is built, and the fixtures it is held to.
struct Copy {
    rust: PathBuf,
    target: PathBuf,
    fixtures: PathBuf,
}

/// What a copy's `xtask parity` said.
struct Run {
    passed: bool,
    said: String,
}

impl Copy {
    /// Builds the copy. No lint stops it: a wrong port may leave a value unused. `quick` is for one build that thousands of
    /// runs share; a build for a single run is sooner done without it.
    fn build(&self, quick: bool, more: &[&str]) -> Result<Output, String> {
        Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--locked", "--package", "xtask"])
            .args(more)
            .current_dir(&self.rust)
            .env("CARGO_TARGET_DIR", &self.target)
            .env("RUSTFLAGS", "--cap-lints=allow")
            .env("CARGO_PROFILE_DEV_OPT_LEVEL", if quick { "1" } else { "0" })
            .output()
            .map_err(|e| format!("cargo did not start: {e}"))
    }

    /// Runs what was built on the real fixtures, for the lanes named (comma-separated), with one wrong port switched on.
    fn run(&self, lanes: &str, on: Option<usize>) -> Result<Run, String> {
        let program = self.target.join("debug").join(format!("xtask{}", std::env::consts::EXE_SUFFIX));
        let mut run = Command::new(&program);
        run.args(["parity", "--lane", lanes]).env(DIR_ENV, &self.fixtures).env_remove(SWITCH);
        if let Some(id) = on {
            run.env(SWITCH, id.to_string());
        }
        let run = run.output().map_err(|e| format!("{} did not start: {e}", program.display()))?;
        let said = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        Ok(Run { passed: run.status.success(), said })
    }

    /// Builds the copy as it stands and holds it to the lanes. `Err` when it does not build.
    fn parity(&self, lanes: &str) -> Result<Run, String> {
        let build = self.build(false, &[])?;
        if !build.status.success() {
            return Err(String::from_utf8_lossy(&build.stderr).into_owned());
        }
        self.run(lanes, None)
    }

    /// Writes the copy's file.
    fn write(&self, file: &str, text: &str) -> Result<(), String> {
        fs::write(self.rust.join(file), text).map_err(|e| format!("cannot write {file}: {e}"))
    }

    /// Reads the copy's file.
    fn read(&self, file: &str) -> Result<String, String> {
        fs::read_to_string(self.rust.join(file)).map_err(|e| format!("cannot read {file}: {e}"))
    }

    /// One build that holds every wrong port that can be switched, and the numbers of those that cannot. The files are
    /// left as they are built.
    fn build_switched(&self, chosen: &[Placed<'_>], plain: &BTreeMap<&str, String>) -> Result<BTreeSet<usize>, String> {
        let mut left: BTreeSet<usize> =
            chosen.iter().enumerate().filter(|(_, placed)| !is_rust(placed.mutant.file)).map(|(id, _)| id).collect();
        // Each round leaves out what the last one stopped at. The compiler finds types first and borrows after, so a
        // few rounds are needed, never as many as there are wrong ports.
        for _ in 0..40 {
            let mut sources: BTreeMap<&str, Source> = BTreeMap::new();
            for (file, text) in plain.iter().filter(|(file, _)| is_rust(file)) {
                let changes: Vec<Change<'_>> = chosen
                    .iter()
                    .enumerate()
                    .filter(|(id, placed)| placed.mutant.file == *file && !left.contains(id))
                    .map(|(id, placed)| Change {
                        at: placed.at..placed.at + placed.mutant.from.len(),
                        to: placed.mutant.to,
                        id,
                    })
                    .collect();
                let source = switched::switched(text, &changes).map_err(|e| format!("{file} {e}"))?;
                left.extend(&source.left);
                sources.insert(file, source);
            }
            let mut roots: BTreeMap<String, String> = BTreeMap::new();
            for (file, source) in &sources {
                self.write(file, &source.text)?;
                let (krate, _) = file.split_once("/src/").ok_or_else(|| format!("{file} is in no crate's src"))?;
                roots.insert(format!("{krate}/src/lib.rs"), String::new());
            }
            for (root, held) in &mut roots {
                *held = sources.get(root.as_str()).map_or_else(|| self.read(root), |source| Ok(source.text.clone()))?;
                self.write(root, &format!("{held}{}", switched::MODULE))?;
            }
            let build = self.build(true, &["--message-format=json"])?;
            // The crates' own files as they were: the next round, and what is built alone, begin from them.
            for (root, held) in &roots {
                self.write(root, held)?;
            }
            if build.status.success() {
                return Ok(left);
            }
            let said = String::from_utf8_lossy(&build.stdout);
            let blamed = switched::blamed(&said, |name| {
                sources.iter().find(|(file, _)| name.replace('\\', "/").ends_with(*file)).map(|(_, source)| source)
            })
            .map_err(|e| format!("the switched copy does not build:\n{e}{}", String::from_utf8_lossy(&build.stderr)))?;
            left.extend(blamed);
        }
        Err("the switched copy still does not build after 40 rounds".to_string())
    }

    /// One wrong port in a build of its own. The file is put back. `Ok(Err(…))` when it does not build.
    fn alone(&self, placed: &Placed<'_>, text: &str) -> Result<Result<Run, String>, String> {
        let Placed { mutant, at } = placed;
        self.write(mutant.file, &format!("{}{}{}", &text[..*at], mutant.to, &text[at + mutant.from.len()..]))?;
        let run = self.parity(mutant.lane);
        self.write(mutant.file, text)?;
        Ok(run)
    }

    /// Every wrong port in `ids`, each switched on in a run of its own, as many side by side as the machine has cores,
    /// and handed to `judge` as it ends.
    fn try_switched(
        &self,
        chosen: &[Placed<'_>],
        ids: &[usize],
        judge: impl FnMut(&Mutant, &Run) + Send,
    ) -> Result<(), String> {
        let next = AtomicUsize::new(0);
        let judge = Mutex::new((judge, Ok(())));
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(1, std::num::NonZero::get) {
                scope.spawn(|| {
                    while let Some(&id) = ids.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let mutant = chosen[id].mutant;
                        let run = self.run(mutant.lane, Some(id));
                        let mut judge = judge.lock().expect("no judging panics");
                        match run {
                            Ok(run) => judge.0(mutant, &run),
                            Err(e) => judge.1 = Err(e),
                        }
                    }
                });
            }
        });
        judge.into_inner().expect("no judging panics").1
    }

    /// Every wrong port in `ids`, each in a build of its own, handed to `judge` as it ends. What is said of those that do
    /// not build.
    fn try_alone(
        &self,
        chosen: &[Placed<'_>],
        ids: &BTreeSet<usize>,
        plain: &BTreeMap<&str, String>,
        mut judge: impl FnMut(&Mutant, &Run),
    ) -> Result<Vec<String>, String> {
        let mut unbuilt = Vec::new();
        for id in ids {
            let mutant = chosen[*id].mutant;
            match self.alone(&chosen[*id], &plain[mutant.file])? {
                Err(errors) => unbuilt.push(format!(
                    "{} \u{b7} {}: it does not build, so it checks nothing\n{errors}",
                    mutant.lane, mutant.what
                )),
                Ok(run) => judge(mutant, &run),
            }
        }
        // Every change was put back, so each was tried on its own.
        for (file, text) in plain {
            if self.read(file)? != *text {
                return Err(format!("{file} was left changed, so what came after it was not tried on its own"));
            }
        }
        Ok(unbuilt)
    }
}

/// A wrong port, and where its text begins in its file.
struct Placed<'a> {
    mutant: &'a Mutant,
    at: usize,
}

/// Where the mutant's text is. It must be there exactly once.
fn place<'a>(mutant: &'a Mutant, text: &str) -> Result<Placed<'a>, String> {
    let mut found = text.match_indices(mutant.from).map(|(at, _)| at);
    match (found.next(), found.count()) {
        (Some(at), 0) => Ok(Placed { mutant, at }),
        (None, _) => Err(format!("{} no longer holds {:?}", mutant.file, mutant.from)),
        (Some(_), more) => {
            Err(format!("{} holds {:?} {} times: the mutant must name one place", mutant.file, mutant.from, more + 1))
        }
    }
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
    let only: Option<Vec<&str>> = args.one("--lane").map(|lanes| lanes.split(',').collect());
    // Every n-th wrong port from the i-th, so each share holds some of every lane and the shares together hold all.
    let (share, shares) = shard(args.one("--shard"))?;
    if let Some(lane) = only.iter().flatten().find(|lane| !LANES.iter().any(|known| known.name == **lane)) {
        return Err(format!("mutants: there is no lane {lane:?}"));
    }
    let rust = repository().join("rust");
    let work = rust.join("target").join("mutants");
    let copy = Copy {
        rust: work.join("src"),
        target: work.join("target"),
        fixtures: fs::canonicalize(committed_dir())
            .map_err(|e| format!("the committed fixtures cannot be found: {e}"))?,
    };
    if copy.rust.exists() {
        fs::remove_dir_all(&copy.rust).map_err(|e| format!("cannot clear {}: {e}", copy.rust.display()))?;
    }
    copy_sources(&rust, &copy.rust, true)?;

    let mut plain: BTreeMap<&str, String> = BTreeMap::new();
    let mut chosen = Vec::new();
    for (index, mutant) in
        mutants::all().filter(|mutant| only.as_ref().is_none_or(|lanes| lanes.contains(&mutant.lane))).enumerate()
    {
        if index % shares == share {
            if !plain.contains_key(mutant.file) {
                plain.insert(mutant.file, copy.read(mutant.file)?);
            }
            chosen.push(
                place(mutant, &plain[mutant.file]).map_err(|e| format!("a stale mutant ({}): {e}", mutant.what))?,
            );
        }
    }
    if chosen.is_empty() {
        return Err("no mutant was chosen".to_string());
    }
    let lanes: BTreeSet<&str> = chosen.iter().map(|placed| placed.mutant.lane).collect();
    let named = lanes.iter().copied().collect::<Vec<_>>().join(",");
    let unchanged = |run: Result<Run, String>| match run {
        Err(e) => Err(format!("the unchanged copy does not build:\n{e}")),
        Ok(run) if run.passed => Ok(()),
        Ok(run) => Err(format!("the unchanged copy fails parity, so no mutant can be judged:\n{}", run.said)),
    };

    let mut wrong = Vec::new();
    let mut judge = |mutant: &Mutant, run: &Run| {
        if caught(run, mutant) {
            println!("  caught    {:<18} {}", mutant.lane, mutant.what);
        } else {
            println!("  SURVIVED  {:<18} {}", mutant.lane, mutant.what);
            let first = run.said.lines().find(|line| line.starts_with("lane ")).unwrap_or("no lane differed");
            wrong.push(format!("{} · {}: the lane did not catch it ({first})", mutant.lane, mutant.what));
        }
    };
    let left = copy.build_switched(&chosen, &plain)?;
    let together: Vec<usize> = (0..chosen.len()).filter(|id| !left.contains(id)).collect();
    if !together.is_empty() {
        println!("mutants: {} in one build, {} in builds of their own", together.len(), left.len());
        unchanged(copy.run(&named, None))?;
        copy.try_switched(&chosen, &together, &mut judge)?;
    }
    for (file, text) in &plain {
        copy.write(file, text)?;
    }

    if !left.is_empty() {
        // The one build, with none switched on, was these files, and every lane passed on it.
        if together.is_empty() {
            unchanged(copy.parity(&named))?;
        }
        let unbuilt = copy.try_alone(&chosen, &left, &plain, &mut judge)?;
        wrong.extend(unbuilt);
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

/// Whether a wrong port in `file` can stand behind a switch. Only Rust can hold one: a style sheet's is built alone.
fn is_rust(file: &str) -> bool {
    Path::new(file).extension().is_some_and(|kind| kind == "rs")
}

#[cfg(test)]
mod tests {
    use super::{is_rust, shard};

    #[test]
    fn only_rust_can_hold_a_switch() {
        assert!(is_rust("crates/neue-core/src/lib.rs"));
        assert!(!is_rust("crates/neue-core/src/ai/report/book/book_html.css"));
        // And there is one of the other kind, so the build that leaves it out is used.
        assert!(neue_lanes::mutants::all().any(|mutant| !is_rust(mutant.file)));
    }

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
