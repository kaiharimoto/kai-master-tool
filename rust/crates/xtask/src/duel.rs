//! `cargo xtask duel-gate`: whole duels between the app's own players, played to their end and again at a room's table
//! (`neue_lanes::duel_evening`), held to the prints of Kotlin's (`fixtures/duel-evening/prints.txt`), a line a duel. A print
//! is of everything the line says: who won and how, the log, each refusal.
//!
//! Each log is then held to the game's rules by itself (`duel_evening::judge`), which no engine is asked for: a build whose rules
//! went wrong is told so though its prints were written again. `--rules` asks for that alone.
//!
//! `--out <file>` keeps the lines, to be read beside Kotlin's (`NEUE_EVENING`, `DuelEveningTest.kt`), and `--logs <folder>`
//! the duels' logs, with each step said. `--write` keeps this build's prints as the ones to be held to, once a change that was
//! meant has been read in the lines.
//!
//! `--hands` plays a thousand tables by hand instead: any row or key on any card, taken back and made again, the replay of it, and a
//! match of three (`HandsEvening.kt`, `NEUE_HANDS`), held to `fixtures/duel-evening/hands.txt`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;
use std::{fs, thread};

use neue_core::sync::sha256;
use neue_lanes::duel_evening::judge::{BY_HAND, TARGET_STANDS};
use neue_lanes::duel_evening::{self, Played};

use crate::args::{Args, Takes};
use crate::repository;

/// The duels whose prints are kept.
const DUELS: i32 = 1000;

fn print(line: &str) -> String {
    sha256::hex_text(line)[..16].to_string()
}

/// The duels of these numbers.
fn played(numbers: &[i32], jobs: usize, one: &(dyn Fn(i32) -> Played + Sync)) -> BTreeMap<i32, Played> {
    let (next, lines) = (AtomicI32::new(0), Mutex::new(BTreeMap::new()));
    thread::scope(|all| {
        for _ in 0..jobs {
            all.spawn(|| {
                while let Some(n) =
                    usize::try_from(next.fetch_add(1, Ordering::Relaxed)).ok().and_then(|i| numbers.get(i))
                {
                    let said = one(*n);
                    lines.lock().unwrap_or_else(PoisonError::into_inner).insert(*n, said);
                }
            });
        }
    });
    lines.into_inner().unwrap_or_else(PoisonError::into_inner)
}

/// What breaks a rule and is known: the app's Search names a card it Sets by where it was in the hand (B232), and may Set a second
/// monster in a turn, one that asks for Tributes with none, or one that cannot be Set. Its move is typed; one the engine makes is never let by. This goes when B232 is mended.
/// And of two monsters of equal ATK a match destroys the attacker alone (B1069), which goes when that is.
fn known(broken: &str) -> bool {
    let of_a_set = ["is Normal Summon", "Tributes and not", "cannot be Normal Summoned"];
    let set = broken.contains(BY_HAND) && of_a_set.iter().any(|said| broken.contains(said));
    set || broken.contains(TARGET_STANDS)
}

/// The rules a match played by typing is asked of. That a card is on the chain by hand is no fault of its.
const RULES: [&str; 6] = [
    "is Normal Summon",
    "Tributes and not",
    "cannot be Normal Summoned",
    "Normal Summoned out of its time",
    "attacks twice",
    "attacks when it cannot",
];

/// What the table of a match of Ai against Ai lets by of the game's rules, each kind with how often and in how many duels.
fn typed(numbers: &[i32]) {
    let mut kinds: BTreeMap<&str, (usize, BTreeSet<i32>, String)> = BTreeMap::new();
    let mut moves = 0;
    for n in numbers {
        let (made, broken) = duel_evening::typed::judged(*n);
        moves += made;
        for b in broken {
            let Some(kind) = RULES.into_iter().find(|kind| b.contains(kind)) else { continue };
            let of = kinds.entry(kind).or_insert_with(|| (0, BTreeSet::new(), format!("duel {n}, {b}")));
            of.0 += 1;
            of.1.insert(*n);
        }
    }
    println!("{} typed matches, {moves} moves", numbers.len());
    for (kind, (times, duels, first)) in kinds {
        println!("  {times} times in {}: {kind} ({first})", duels.len());
    }
}

/// `n print`, a line each.
fn read(text: &str) -> Result<BTreeMap<i32, String>, String> {
    let row = |line: &str| {
        let (n, print) = line.split_once(' ')?;
        Some((n.parse().ok()?, print.to_string()))
    };
    let kept: Option<BTreeMap<i32, String>> = text.lines().map(row).collect();
    kept.filter(|kept| kept.len() == text.lines().count()).ok_or_else(|| "the prints cannot be read".to_string())
}

/// The numbers whose line is not the one kept.
fn differing(lines: &BTreeMap<i32, String>, kept: &BTreeMap<i32, String>) -> Vec<i32> {
    lines.iter().filter(|(n, line)| kept.get(n) != Some(&print(line))).map(|(n, _)| *n).collect()
}

pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read(
        "duel-gate",
        args,
        &[
            ("--from", Takes::One),
            ("--to", Takes::One),
            ("--jobs", Takes::One),
            ("--out", Takes::One),
            ("--logs", Takes::One),
            ("--write", Takes::Nothing),
            ("--hands", Takes::Nothing),
            ("--rules", Takes::Nothing),
            ("--typed", Takes::Nothing),
        ],
    )?;
    let number = |name: &str, default: i32| -> Result<i32, String> {
        args.one(name).map_or(Ok(default), |text| text.parse().map_err(|_| format!("{name} is not a number")))
    };
    let threads = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let jobs = usize::try_from(number("--jobs", i32::try_from(threads).unwrap_or(1))?.max(1)).unwrap_or(1);
    let numbers: Vec<i32> = (number("--from", 1)?..=number("--to", DUELS)?).collect();
    if cfg!(debug_assertions) {
        println!("duel-gate: a debug build; the gate is built in release (cargo run --release -p xtask -- duel-gate)");
    }
    let logs = args.one("--logs").map(PathBuf::from);
    if let Some(folder) = &logs {
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let started = Instant::now();
    if args.has("--typed") {
        typed(&numbers);
        return Ok(());
    }
    let by_hand = args.has("--hands");
    let lines = played(&numbers, jobs, &|n| {
        if by_hand {
            Played { line: duel_evening::hands::line(n), broken: Vec::new() }
        } else {
            duel_evening::played(n, logs.as_deref())
        }
    });
    let seconds = started.elapsed().as_secs_f64();
    let broken: Vec<String> =
        lines.iter().flat_map(|(n, p)| p.broken.iter().map(move |b| format!("  duel {n}, {b}"))).collect();
    let (known, broken): (Vec<String>, Vec<String>) = broken.into_iter().partition(|b| known(b));
    let lines: BTreeMap<i32, String> = lines.into_iter().map(|(n, p)| (n, p.line)).collect();
    let whole = lines.values().fold(String::new(), |all, line| all + line + "\n");
    println!("neue-core: {} duels, print {} ({seconds:.1} s on {jobs} threads)", lines.len(), print(&whole));
    if let Some(out) = args.one("--out") {
        fs::write(out, &whole).map_err(|e| format!("{out}: {e}"))?;
    }
    if !by_hand {
        println!("the game's rules: {} broken, and {} more that are known (B232, B1069)", broken.len(), known.len());
    }
    if !broken.is_empty() {
        let shown = broken.iter().take(20).cloned().collect::<Vec<_>>().join("\n");
        return Err(format!("the duel gate failed: {} rules of the game broken\n{shown}", broken.len()));
    }
    if args.has("--rules") {
        return Ok(());
    }
    let file = repository().join("fixtures/duel-evening").join(if by_hand { "hands.txt" } else { "prints.txt" });
    if args.has("--write") {
        if numbers.first() != Some(&1) || numbers.len() < usize::try_from(DUELS).unwrap_or(usize::MAX) {
            return Err(format!("the prints are written of every duel at once, from 1 to {DUELS} at the least"));
        }
        let mut text = String::new();
        for (n, line) in &lines {
            let _ = writeln!(text, "{n} {}", print(line));
        }
        return fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()));
    }
    let kept = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display())).and_then(|t| read(&t))?;
    let wrong = differing(&lines, &kept);
    if lines.is_empty() || !wrong.is_empty() {
        let shown = wrong.iter().take(5).map(|n| format!("  {}", lines[n].chars().take(300).collect::<String>()));
        return Err(format!(
            "the duel gate failed: {} of {} duels are not as kept\n{}",
            wrong.len(),
            lines.len(),
            shown.collect::<Vec<_>>().join("\n")
        ));
    }
    println!("duel gate: {} whole duels, every line of them as Kotlin's", lines.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duel_that_says_another_word_is_not_the_one_kept() {
        let line = "1|WW|full 0 lp 9| ";
        let kept = read(&format!("1 {}\n2 {}\n", print(line), print("2|"))).expect("prints");
        let lines = |said: &str| BTreeMap::from([(1, said.to_string())]);
        assert!(differing(&lines(line), &kept).is_empty());
        assert_eq!(differing(&lines("1|WW|full 0 lp 8| "), &kept), [1]);
        assert_eq!(differing(&BTreeMap::from([(3, "3|".to_string())]), &kept), [3], "one nobody kept");
        assert!(read("1 a\n1 b\n").is_err() && read("a\n").is_err());
    }
}
