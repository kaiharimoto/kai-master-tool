//! `cargo xtask deps`: what the workspace is built from.
//!
//! Three rules, read off `cargo metadata` for the locked dependency graph:
//!
//! - **Licences.** The repository is MIT and public. Every package's licence expression must be met by licences on
//!   [`ALLOWED`]; a package with no expression, or one this cannot read, fails. A licence is added to the list on
//!   purpose, with its duties read first (attribution in the app, a notice in the installers).
//! - **No network before its stage.** The preview must not be able to write to a person's cloud before it reads
//!   all of their data (`docs/perf/RUST-PLAN.md` §1). Until the stage that builds sync, no package that speaks a
//!   network protocol may be in the graph at all ([`NETWORK`]): what is not linked cannot be called.
//! - **Names of its own.** Kotlin's updater, its keeper and its scripts find the shipping app by its program's name
//!   and end it by that name. Nothing this workspace builds may carry one of the Kotlin app's names
//!   (`neue_profile::production_name`), so nothing the preview installs can be taken for it.

use std::collections::BTreeMap;
use std::process::Command;

use serde_json::Value;

use crate::repository;

/// The licences a dependency may be under.
const ALLOWED: [&str; 11] = [
    "MIT",
    "MIT-0",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "Unicode-3.0",
    "Unlicense",
    "0BSD",
];

/// Packages that open sockets or speak a network protocol. None may be in the graph before the sync stage.
const NETWORK: [&str; 34] = [
    "async-std",
    "attohttpc",
    "aws-config",
    "curl",
    "curl-sys",
    "google-drive3",
    "h2",
    "h3",
    "hickory-resolver",
    "hyper",
    "hyper-util",
    "isahc",
    "lettre",
    "minreq",
    "mio",
    "native-tls",
    "oauth2",
    "object_store",
    "opendal",
    "openssl",
    "openssl-sys",
    "quinn",
    "reqwest",
    "rustls",
    "smol",
    "socket2",
    "ssh2",
    "surf",
    "tokio",
    "tokio-tungstenite",
    "tonic",
    "tungstenite",
    "ureq",
    "yup-oauth2",
];

/// Whether a package or a program of this workspace is named for the Kotlin app.
fn reserved(name: &str) -> bool {
    neue_profile::production_name(name).is_some() || neue_profile::production_name(&name.replace('_', "-")).is_some()
}

/// Whether an SPDX expression is met by [`ALLOWED`] alone. `None` when the expression cannot be read.
///
/// `expression = term ("OR" term)*`, `term = factor ("AND" factor)*`, `factor = "(" expression ")" | licence`,
/// where a licence is an identifier with an optional `WITH exception`. The old `MIT/Apache-2.0` is `OR`.
fn allowed(expression: &str) -> Option<bool> {
    let spaced = expression.replace('(', " ( ").replace(')', " ) ").replace('/', " OR ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut at = 0;
    let verdict = any(&tokens, &mut at)?;
    (at == tokens.len()).then_some(verdict)
}

fn any(tokens: &[&str], at: &mut usize) -> Option<bool> {
    let mut verdict = all(tokens, at)?;
    while tokens.get(*at).is_some_and(|t| t.eq_ignore_ascii_case("OR")) {
        *at += 1;
        // Both sides are read whatever the first one was, so a malformed tail is still refused.
        let other = all(tokens, at)?;
        verdict = verdict || other;
    }
    Some(verdict)
}

fn all(tokens: &[&str], at: &mut usize) -> Option<bool> {
    let mut verdict = one(tokens, at)?;
    while tokens.get(*at).is_some_and(|t| t.eq_ignore_ascii_case("AND")) {
        *at += 1;
        let other = one(tokens, at)?;
        verdict = verdict && other;
    }
    Some(verdict)
}

fn one(tokens: &[&str], at: &mut usize) -> Option<bool> {
    let token = *tokens.get(*at)?;
    *at += 1;
    if token == "(" {
        let verdict = any(tokens, at)?;
        (tokens.get(*at) == Some(&")")).then(|| *at += 1)?;
        return Some(verdict);
    }
    if matches!(token, ")" | "AND" | "OR" | "WITH") {
        return None;
    }
    let mut licence = token.to_string();
    if tokens.get(*at).is_some_and(|t| t.eq_ignore_ascii_case("WITH")) {
        let exception = tokens.get(*at + 1).filter(|t| !matches!(**t, "(" | ")" | "AND" | "OR" | "WITH"))?;
        licence = format!("{token} WITH {exception}");
        *at += 2;
    }
    Some(ALLOWED.contains(&licence.as_str()))
}

pub fn run() -> Result<(), String> {
    let manifest = repository().join("rust/Cargo.toml");
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--manifest-path"])
        .arg(&manifest)
        .output()
        .map_err(|e| format!("cargo metadata did not start: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    let metadata: Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata is not JSON: {e}"))?;
    let packages = metadata["packages"].as_array().ok_or("cargo metadata names no packages")?;
    if packages.is_empty() {
        return Err("cargo metadata names no packages".to_string());
    }

    let mut wrong = Vec::new();
    let mut by_licence: BTreeMap<String, usize> = BTreeMap::new();
    for package in packages {
        let name = package["name"].as_str().unwrap_or("(no name)");
        let version = package["version"].as_str().unwrap_or("?");
        match package["license"].as_str() {
            None => wrong.push(format!("{name} {version}: no licence expression")),
            Some(expression) => {
                *by_licence.entry(expression.to_string()).or_default() += 1;
                match allowed(expression) {
                    Some(true) => {}
                    Some(false) => {
                        wrong.push(format!("{name} {version}: {expression} is not met by the allowed licences"));
                    }
                    None => {
                        wrong.push(format!("{name} {version}: the licence expression {expression:?} cannot be read"));
                    }
                }
            }
        }
        if NETWORK.contains(&name) {
            wrong.push(format!("{name} {version}: a network package, before the stage that builds sync"));
        }
    }

    // What this workspace itself builds: each package and each program in it.
    let members: Vec<&str> = metadata["workspace_members"]
        .as_array()
        .ok_or("cargo metadata names no workspace members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut built = 0;
    for package in packages.iter().filter(|package| package["id"].as_str().is_some_and(|id| members.contains(&id))) {
        let name = package["name"].as_str().unwrap_or("(no name)");
        let targets = package["targets"].as_array().map(Vec::as_slice).unwrap_or_default();
        for built_name in std::iter::once(name).chain(targets.iter().filter_map(|target| target["name"].as_str())) {
            built += 1;
            if reserved(built_name) {
                wrong.push(format!(
                    "{name}: {built_name:?} is one of the Kotlin app's names, which nothing here may carry"
                ));
            }
        }
    }
    if built == 0 {
        return Err("cargo metadata names nothing this workspace builds".to_string());
    }

    println!("dependencies: {} packages", packages.len());
    for (licence, count) in &by_licence {
        println!("  {count:>4}  {licence}");
    }
    if wrong.is_empty() {
        println!(
            "every licence is allowed, no network package is in the graph, and none of {built} names built here is the Kotlin app's"
        );
        Ok(())
    } else {
        Err(format!("the dependency graph is refused:\n  {}", wrong.join("\n  ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_met_by_allowed_licences() {
        for expression in [
            "MIT",
            "MIT OR Apache-2.0",
            "Apache-2.0 OR MIT",
            "MIT/Apache-2.0",
            "(MIT OR Apache-2.0) AND Unicode-3.0",
            "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
            "GPL-3.0-only OR MIT",
            "MIT AND (BSD-3-Clause OR GPL-2.0-only)",
            "Unlicense OR MIT",
            "mit or MIT",
        ] {
            assert_eq!(allowed(expression), Some(true), "{expression}");
        }
    }

    #[test]
    fn expressions_that_are_not() {
        for expression in [
            "GPL-3.0-only",
            "MIT AND GPL-3.0-only",
            "GPL-3.0-only WITH Classpath-exception-2.0",
            "MPL-2.0",
            "LGPL-2.1-or-later OR GPL-3.0-only",
            "(MIT OR Apache-2.0) AND LGPL-3.0-only",
            "Apache-2.0 WITH Some-other-exception",
            "mit",
        ] {
            assert_eq!(allowed(expression), Some(false), "{expression}");
        }
    }

    #[test]
    fn expressions_that_cannot_be_read_are_refused() {
        for expression in [
            "",
            "MIT OR",
            "(MIT",
            "MIT)",
            "MIT AND AND MIT",
            "OR MIT",
            "MIT WITH",
            "MIT Apache-2.0",
            "()",
            "MIT WITH (",
        ] {
            assert_eq!(allowed(expression), None, "{expression:?}");
        }
    }

    #[test]
    fn the_kotlin_apps_names_are_reserved() {
        for name in [
            "NeueMasterTool",
            "neuemastertool",
            "neue-master-tool",
            "neue_master_tool",
            "NeueMasterTool-preview",
            "mastertool_studio",
        ] {
            assert!(reserved(name), "{name}");
        }
        for name in [
            "neue-core",
            "neue_core",
            "neue-profile",
            "neue-lanes",
            "neue-parity",
            "xtask",
            "neue-rs-preview",
            "NeueRsPreview",
        ] {
            assert!(!reserved(name), "{name}");
        }
    }

    #[test]
    fn the_lists_are_sorted_and_single() {
        assert!(NETWORK.windows(2).all(|pair| pair[0] < pair[1]), "sorted, so a duplicate or a typo shows in review");
    }
}
