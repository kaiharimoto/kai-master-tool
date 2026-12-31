//! The Rust workspace's own commands, run as `cargo xtask <command>` from `rust/`.
//!
//! - `parity [--fresh <folder>]`: the port against Kotlin's answers, then the comparison against changed ones; with
//!   `--stirred <folder>`, against its answers on random inputs; with `--lane <name> --write`, once Kotlin is gone, the answers
//!   written anew.
//! - `trace-gate --trace <folder>`: the duel's physics in neue-core against Kotlin's engine trace, the counts held.
//! - `ladder-gate --trace <folder>`: the ladder's players in neue-core against Kotlin's at the app's own strength, every
//!   call and decision held; built in release.
//! - `ladder-play --book <file>`: the ladder of the bench played by neue-core's own players, every game its book lacks, and what
//!   it then reads; built in release.
//! - `mapper-gate --trace <folder>`: the Gameplay Mapper in neue-core against Kotlin's at the app's own budgets, every
//!   map, library, stress result and puzzle answer held; built in release.
//! - `duel-gate`: a thousand whole duels between the app's own players, held to the prints of Kotlin's, and
//!   with `--hands` a thousand tables played by hand.
//! - `deps`: every dependency's licence, no network crate before its stage, no UI toolkit before one is chosen, and
//!   no name of the Kotlin app's.
//! - `notices [--check]`: who wrote what the app is built with, and their licences, written into `packaging/`, or checked.
//! - `mutants [--lane <name>[,<name>…]] [--shard <i>/<n>]`: every wrong port a lane lists, built and held to failing
//!   that lane; a share of them with `--shard`, so CI runs the shares side by side.
//! - `specimen [--fresh <folder>] [--candidate <folder> --require <class>] [--rank <report>...]`: Kotlin's picture of
//!   the type and the looks, the controls that prove its comparison, a render held to it, and renders in order.
//! - `tables [--check]`: the JVM's character tables written into the port from Kotlin's answers, or checked.
//! - `exchange --write <folder> | --read <folder>`: a database written for the Kotlin app to read, or the ones it
//!   wrote read back, each held to `fixtures/exchange/store.json`.
//! - `stored [--check]`: the stored documents' types written into the port from Kotlin's serializers, or checked.
//! - `stored --against <tag>…`: every key a Kotlin release stores in its settings, webs and Prep rows is one the port knows.
//! - `kept <tag>…`: every field a release stores is read here as it reads it (`docs/rust/start/areas/storage.md`).
//! - `older <tag or commit>`: every document this build stores, each field set to something, read and written again by an
//!   older build, Kotlin or Rust: what it refuses, drops or changes.
//! - `update-scripts <a new folder>`: the scripts an update runs, for a real Windows and a real Mac to try.
//! - `stores [--check]`: every store the Kotlin app keeps, found in its source, and what the Rust app does with each,
//!   written to `docs/release/STORES.md`, or checked.
//! - `traced [--check]`: Ai's head and Chessy's ears written into the port from Kotlin's traced numbers, or checked.
//! - `copy-check <folder>`: a copy of a data folder read, written back and compared, and its backups restored.
//! - `backup-out <folder>`: the Kotlin app's backup restored and backed up again by the preview, for Kotlin to restore.
//! - `guest`: the Lounge's page built for this machine, and nothing of the app in it that a friend never comes to; where
//!   something is, the road that leads to it.
//! - `kit-page --candidate <folder>`: the Rust kit's own page against the studio's, held to the raster bound.
//! - `builder-page --candidate <folder>`: the Rust builder page against the studio's, the page and every element held
//!   to the raster bound.
//!
//! Each prints what it counted and exits with 1 when anything is wrong, so CI's steps are these and nothing else:
//! what a person runs at their desk is what the build runs. An argument a command does not take is one of the
//! things that are wrong ([`args`]).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod args;
mod builder_page;
mod copy_check;
mod deps;
mod duel;
mod exchange;
mod guest;
mod kept;
mod kit_page;
mod ladder;
mod ladder_play;
mod mapper;
mod mutants;
mod notices;
mod older;
mod older_kinds;
mod packaging;
mod parity;
mod specimen;
mod stored;
mod stores;
mod switched;
mod tables;
mod trace;
mod traced;
mod update_scripts;

/// The repository's root: this crate is `rust/crates/xtask`.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The folder given as `--fresh`: one Kotlin has just written, with `how`.
///
/// The committed folder is refused. Compared with itself it is the same, which says nothing about what Kotlin
/// answers today and reads on the screen as if it did.
fn fresh(given: &str, committed: &Path, how: &str) -> Result<PathBuf, String> {
    let folder = PathBuf::from(given);
    let real = fs::canonicalize(&folder).map_err(|e| format!("--fresh {given}: {e}"))?;
    let theirs = fs::canonicalize(committed).map_err(|e| format!("{}: {e}", committed.display()))?;
    if real == theirs {
        return Err(format!(
            "--fresh {given} is the committed folder, and comparing it with itself says nothing.
             It takes a folder Kotlin has just written: {how}"
        ));
    }
    Ok(folder)
}

const USAGE: &str = "cargo xtask parity [--fresh <folder> | --lane <name>[,<name>…] [--write | --words] | --stirred <folder>]
cargo xtask trace-gate --trace <folder> [--min-moves <n>] [--min-actions <n>]
cargo run --release -p xtask -- ladder-gate --trace <folder> [--min-games <n>] [--min-cues <n>] [--min-decisions <n>] [--jobs <n>]
cargo run --release -p xtask -- ladder-play --book <file> [--jobs <n>]
cargo run --release -p xtask -- mapper-gate --trace <folder> [--min-hands <n>] [--min-moves <n>] [--jobs <n>] [--show <n>]
cargo run --release -p xtask -- duel-gate [--from <n>] [--to <n>] [--jobs <n>] [--out <file>] [--logs <folder>] [--hands] [--rules] [--write]
cargo xtask deps
cargo xtask notices [--check]
cargo xtask mutants [--lane <name>[,<name>...]] [--shard <i>/<n>]
cargo xtask tables [--check]
cargo xtask exchange --write <folder> | --read <folder>
cargo xtask stored [--check] [--from <folder>] | --against <tag or file>…
cargo xtask stores [--check]
cargo xtask kept <tag or file>…
cargo xtask older <tag or commit>
cargo xtask update-scripts <a new folder>
cargo xtask traced [--check] [--from <folder>]
cargo xtask guest
cargo xtask copy-check <a copy of a data folder>
cargo xtask backup-out <folder>
cargo xtask kit-page --candidate <folder>
cargo xtask builder-page --candidate <folder>
cargo xtask specimen [--controls] [--brief <folder>] [--fresh <folder>] [--candidate <folder> --require <equal|eighth|quarter|beyond> [--report <file>] [--differences <folder>]] [--rank <report>...]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("parity") => parity::run(&args[1..]),
        Some("trace-gate") => trace::run(&args[1..]),
        Some("ladder-gate") => ladder::run(&args[1..]),
        Some("ladder-play") => ladder_play::run(&args[1..]),
        Some("mapper-gate") => mapper::run(&args[1..]),
        Some("duel-gate") => duel::run(&args[1..]),
        Some("deps") => deps::run(&args[1..]),
        Some("notices") => notices::run(&args[1..]),
        Some("mutants") => mutants::run(&args[1..]),
        Some("specimen") => specimen::run(&args[1..]),
        Some("tables") => tables::run(&args[1..]),
        Some("guest") => {
            args::Args::read("guest", &args[1..], &[]).and_then(|_| guest::run(&repository().join("rust")))
        }
        Some("exchange") => exchange::run(&args[1..]),
        Some("stored") => stored::run(&args[1..]),
        Some("stores") => stores::run(&args[1..]),
        Some("kept") => kept::run(&args[1..]),
        Some("older") => older::run(&args[1..]),
        Some("update-scripts") => update_scripts::run(&args[1..]),
        Some("traced") => traced::run(&args[1..]),
        Some("copy-check") => copy_check::run(&args[1..]),
        Some("backup-out") => copy_check::backup_out(&args[1..]),
        Some("kit-page") => kit_page::run(&args[1..]),
        Some("builder-page") => builder_page::run(&args[1..]),
        _ => Err(format!("usage:\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_folder_is_not_a_fresh_one() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let committed = scratch.path().join("committed");
        let other = scratch.path().join("other");
        fs::create_dir_all(committed.join("inner")).expect("folders");
        fs::create_dir_all(&other).expect("folders");

        let given = other.to_str().expect("a path in words");
        assert_eq!(fresh(given, &committed, "how").expect("another folder is taken"), other);

        // The committed folder by its own name, by a longer way round, and with a trailing separator.
        let round = committed.join("inner").join("..");
        for same in [committed.clone(), round, committed.join("")] {
            let why = fresh(same.to_str().expect("a path in words"), &committed, "write it like this")
                .expect_err("the committed folder was taken as fresh");
            assert!(why.contains("is the committed folder") && why.contains("write it like this"), "{why}");
        }

        let missing = scratch.path().join("nothing-here");
        let why = fresh(missing.to_str().expect("a path in words"), &committed, "how").expect_err("no such folder");
        assert!(why.starts_with("--fresh "), "{why}");
    }
}
