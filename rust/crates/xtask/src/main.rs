//! The Rust workspace's own commands, run as `cargo xtask <command>` from `rust/`.
//!
//! - `parity [--fresh <folder>]`: the port against Kotlin's answers, then the comparison against changed ones.
//! - `trace-gate --trace <folder>`: the duel physics prototype against Kotlin's engine trace, with the counts held.
//! - `deps`: every dependency's licence, no network crate before its stage, no UI toolkit before one is chosen, and
//!   no name of the Kotlin app's.
//! - `mutants [--lane <name>]`: every wrong port a lane lists, built and held to failing that lane.
//! - `specimen [--fresh <folder>] [--candidate <folder> --require <class>] [--rank <report>...]`: Kotlin's picture of
//!   the type and the looks, the controls that prove its comparison, a render held to it, and renders in order.
//!
//! Each prints what it counted and exits with 1 when anything is wrong, so CI's steps are these and nothing else:
//! what a person runs at their desk is what the build runs.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod deps;
mod mutants;
mod parity;
mod specimen;
mod trace;

/// The repository's root: this crate is `rust/crates/xtask`.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The value after `name` among the arguments, when it is there.
fn option(args: &[String], name: &str) -> Result<Option<String>, String> {
    match args.iter().position(|arg| arg == name) {
        None => Ok(None),
        Some(at) => args.get(at + 1).cloned().map(Some).ok_or_else(|| format!("{name} needs a value")),
    }
}

const USAGE: &str = "cargo xtask parity [--fresh <folder>]
cargo xtask trace-gate --trace <folder> [--min-moves <n>] [--min-actions <n>]
cargo xtask deps
cargo xtask mutants [--lane <name>]
cargo xtask specimen [--controls] [--brief <folder>] [--fresh <folder>] [--candidate <folder> --require <equal|eighth|quarter|beyond> [--report <file>] [--differences <folder>]] [--rank <report>...]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("parity") => parity::run(&args[1..]),
        Some("trace-gate") => trace::run(&args[1..]),
        Some("deps") => deps::run(),
        Some("mutants") => mutants::run(&args[1..]),
        Some("specimen") => specimen::run(&args[1..]),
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
