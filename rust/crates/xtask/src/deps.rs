//! `cargo xtask deps`: what the workspace is built from.
//!
//! Four rules, read off `cargo metadata` for the locked dependency graph as each system the preview ships on builds it
//! ([`TARGETS`]):
//!
//! - **Licences.** The repository is MIT and public. Every package's licence expression must be met by licences on
//!   [`ALLOWED`]; a package with no expression, or one this cannot read, fails. A licence is added to the list on
//!   purpose, with its duties read first (attribution in the app, a notice in the installers).
//! - **One way out before its stage.** The preview must not be able to write to a person's cloud before it reads
//!   all of their data (`docs/perf/RUST-PLAN.md` §1). Until the stage that builds sync, the one network client is
//!   `neue-net`'s, which asks YGOPRODeck for the card pool and its pictures and nothing else (`docs/rust/R3.md`): its
//!   packages ([`CLIENT`]) may be used only by it and reached only by it and the apps ([`NETWORKED`]), and every other
//!   package that speaks a network protocol is refused anywhere ([`NETWORK`]): what is not linked cannot be called.
//! - **One toolkit, and only where it draws.** The toolkit chosen is Skia direct (skia-safe, winit, AccessKit;
//!   `docs/rust/R0.md`). Its packages ([`CHOSEN`]) may be in the graph only under the crates that draw ([`DRAWING`]),
//!   so the parity lanes, the wrong ports, the store and the core build without it; every other toolkit, and the
//!   windowing, drawing and text packages one is built on, is refused anywhere ([`TOOLKITS`]). Android's own packages
//!   ([`ANDROID`]: `GameActivity`'s glue, the NDK's bindings, EGL's contexts; `docs/rust/R5.md`) may be used only by the
//!   Android app, and the engine a trained network runs on ([`ENGINE`]) only by `neue-prior`, for the desktop's.
//! - **Names of its own.** Kotlin's updater, its keeper and its scripts find the shipping app by its program's name
//!   and end it by that name. Nothing this workspace builds may carry one of the Kotlin app's names
//!   (`neue_profile::production_name`), so nothing the preview installs can be taken for it.

use std::collections::BTreeMap;
use std::process::Command;

use serde_json::Value;

use crate::args::Args;
use crate::repository;

/// The licences a dependency may be under.
const ALLOWED: [&str; 12] = [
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
    // The Boost Software License, allowed by kai (2026-12-22) for the clipboard on Windows. Its notice goes with copies of
    // the source; a program shipped built owes none. Not the Business Source License, which is BUSL-1.1 and refused.
    "BSL-1.0",
];

/// Packages that open sockets or speak a network protocol. Before the sync stage, none may be in the graph but the one
/// client ([`CLIENT`]).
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

/// The preview's one network client (`neue-net`): HTTPS GET requests through rustls, and what the system is told of the
/// sockets it opens itself (`socket2`). On [`NETWORK`], and allowed only
/// as [`NETWORKED`] says.
const CLIENT: [&str; 3] = ["rustls", "socket2", "ureq"];

/// The crates that may reach [`CLIENT`]: `neue-net`, which alone may use it itself, and through it the apps, the desktop's
/// and Android's (`docs/rust/R5.md`, R5.2), Ai's connections (R6.7b), and the operator, which only opens a door of its own on this
/// computer (R6.8b).
const NETWORKED: [&str; 6] = ["neue-ai", "neue-android", "neue-app", "neue-net", "neue-operator", "neue-runs"];

/// The one crate that may use [`CLIENT`] itself: every request goes through its host list.
const CLIENT_USER: [&str; 1] = ["neue-net"];

/// What runs the Mapper's trained network (`docs/phases/M.md` §4.4): the core, the pages and the parity lanes know only the
/// seam it stands behind (`PriorNet`), and a phone, which trains nothing, does not carry it.
const ENGINE: [&str; 5] = ["ort", "tract", "tract-core", "tract-hir", "tract-onnx"];

/// The crates that may reach [`ENGINE`]: `neue-prior`, and the desktop's app through it.
const TRAINED: [&str; 2] = ["neue-app", "neue-prior"];

/// The one crate that may use [`ENGINE`] itself.
const ENGINE_USER: [&str; 1] = ["neue-prior"];

/// The chosen toolkit's packages (`docs/rust/R0.md`, `docs/rust/R3.md`): allowed only under [`DRAWING`].
const CHOSEN: [&str; 3] = ["skia-bindings", "skia-safe", "winit"];

/// The workspace's crates that draw, and the only ones whose graphs may hold the [`CHOSEN`] toolkit.
const DRAWING: [&str; 9] = [
    "neue-android",
    "neue-app",
    "neue-guest",
    "neue-host",
    "neue-kit",
    "neue-operator",
    "neue-pages",
    "neue-pages-common",
    "neue-runs",
];

/// The Android app's own packages (`docs/rust/R5.md`): `GameActivity`'s glue, the NDK's bindings and EGL's contexts.
/// Allowed only as [`ANDROID_REACH`] and [`ANDROID_USER`] say.
const ANDROID: [&str; 3] = ["android-activity", "glutin", "ndk"];

/// The crates whose graphs may hold [`ANDROID`]: the Android app, the desktop's window, which reaches `GameActivity`'s glue
/// and the NDK's bindings through winit and softbuffer as the Android triples resolve it and is never built there, and the
/// machine's sound, whose speaker is the NDK's on a phone (`cpal`).
const ANDROID_REACH: [&str; 3] = ["neue-android", "neue-app", "neue-devices"];

/// The one crate that may use [`ANDROID`] itself.
const ANDROID_USER: [&str; 1] = ["neue-android"];

/// UI toolkits other than the chosen one, and the windowing, drawing and text packages they are built on: refused
/// anywhere, so a second toolkit cannot come in under the first. A toolkit not named here still brings one of these.
const TOOLKITS: [&str; 35] = [
    "cosmic-text",
    "dioxus",
    "druid",
    "eframe",
    "egui",
    "femtovg",
    "floem",
    "fontdue",
    "freya",
    "gpui",
    "gtk4",
    "i-slint-backend-winit",
    "i-slint-compiler",
    "i-slint-core",
    "i-slint-renderer-femtovg",
    "i-slint-renderer-skia",
    "i-slint-renderer-software",
    "iced",
    "makepad-widgets",
    "masonry",
    "parley",
    "relm4",
    "skrifa",
    "slint",
    "slint-build",
    "swash",
    "tao",
    "tauri",
    "tiny-skia",
    "vello",
    "vello_common",
    "vello_cpu",
    "wgpu",
    "wry",
    "xilem",
];

/// Why a package may not be in the graph by its name alone, when it may not.
fn refused(name: &str) -> Option<&'static str> {
    if NETWORK.contains(&name) && !CLIENT.contains(&name) {
        Some("a network package, before the stage that builds sync")
    } else if TOOLKITS.contains(&name) {
        Some("a UI toolkit or a part of one, other than the one chosen")
    } else {
        None
    }
}

/// Whether a package or a program of this workspace is named for the Kotlin app.
pub(crate) fn reserved(name: &str) -> bool {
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

/// What a dependency graph holds, when nothing in it is refused.
#[derive(Debug)]
struct Graph {
    packages: usize,
    by_licence: BTreeMap<String, usize>,
    built: usize,
}

/// A rule of where some packages may be in the graph: which workspace crates may reach them through their dependencies
/// of any kind, and which may name them as dependencies of their own.
struct Placement {
    /// The packages placed.
    packages: &'static [&'static str],
    /// The crates whose graphs may hold them.
    reach: &'static [&'static str],
    /// The crates that may depend on them directly.
    direct: &'static [&'static str],
    /// What they are, said in each line.
    what: &'static str,
}

/// Where the chosen toolkit, the one network client and Android's own packages may be.
const PLACEMENTS: [Placement; 4] = [
    Placement {
        packages: &CHOSEN,
        reach: &DRAWING,
        direct: &DRAWING,
        what: "the toolkit, which only the crates that draw may",
    },
    Placement {
        packages: &CLIENT,
        reach: &NETWORKED,
        direct: &CLIENT_USER,
        what: "the network client, which only neue-net may use and only it, the apps and Ai's connections may reach",
    },
    Placement {
        packages: &ANDROID,
        reach: &ANDROID_REACH,
        direct: &ANDROID_USER,
        what: "Android's own packages, which only neue-android may use",
    },
    Placement {
        packages: &ENGINE,
        reach: &TRAINED,
        direct: &ENGINE_USER,
        what: "the engine a trained network runs on, which only neue-prior may use and only it and the desktop's app may reach",
    },
];

/// Each workspace crate that reaches a placed package where its [`Placement`] does not allow it: a line for each, naming
/// the package.
fn misplaced(metadata: &Value, packages: &[Value], members: &[&str]) -> Result<Vec<String>, String> {
    let name_of: BTreeMap<&str, &str> =
        packages.iter().filter_map(|package| Some((package["id"].as_str()?, package["name"].as_str()?))).collect();
    let placed = |name: &str| PLACEMENTS.iter().any(|placement| placement.packages.contains(&name));
    if !name_of.values().any(|name| placed(name)) {
        return Ok(Vec::new());
    }
    let nodes = metadata["resolve"]["nodes"].as_array().ok_or("cargo metadata has no resolved graph to read")?;
    let edges: BTreeMap<&str, Vec<&str>> = nodes
        .iter()
        .filter_map(|node| {
            let id = node["id"].as_str()?;
            let to = node["dependencies"].as_array()?.iter().filter_map(Value::as_str).collect();
            Some((id, to))
        })
        .collect();
    let mut wrong = Vec::new();
    for member in members {
        let name = name_of.get(member).copied().unwrap_or("(no name)");
        let direct: Vec<&str> = edges
            .get(member)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(|id| name_of.get(id).copied())
            .collect();
        let mut seen: Vec<&str> = vec![member];
        let mut next = 0;
        while next < seen.len() {
            for to in edges.get(seen[next]).map(Vec::as_slice).unwrap_or_default() {
                if !seen.contains(to) {
                    seen.push(to);
                }
            }
            next += 1;
        }
        let reached: Vec<&str> = seen.iter().filter_map(|id| name_of.get(id).copied()).collect();
        for placement in &PLACEMENTS {
            for package in placement.packages {
                if !placement.reach.contains(&name) && reached.contains(package) {
                    wrong.push(format!("{name}: reaches {package}, {}", placement.what));
                } else if !placement.direct.contains(&name) && direct.contains(package) {
                    wrong.push(format!("{name}: uses {package} itself, {}", placement.what));
                }
            }
        }
    }
    Ok(wrong)
}

/// Reads `cargo metadata`'s answer by the four rules. Everything wrong is listed, not the first thing.
fn judge(metadata: &Value) -> Result<Graph, String> {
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
        if let Some(why) = refused(name) {
            wrong.push(format!("{name} {version}: {why}"));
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
    wrong.extend(misplaced(metadata, packages, &members)?);
    if wrong.is_empty() {
        Ok(Graph { packages: packages.len(), by_licence, built })
    } else {
        Err(format!("the dependency graph is refused:\n  {}", wrong.join("\n  ")))
    }
}

/// The systems the preview is built for: the graph is judged as each builds it, so a package only another target pulls
/// in (winit's browser support brings an async runtime for WebAssembly) is not counted against a desktop. Android's two
/// (`docs/rust/R5.md`): a device, and an emulator on an x86-64 machine.
pub(crate) const TARGETS: [&str; 6] = [
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-linux-android",
    "x86_64-linux-android",
];

/// `cargo metadata`'s answer for the locked graph as `target` builds it.
pub(crate) fn metadata(target: &str) -> Result<Value, String> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--filter-platform", target, "--manifest-path"])
        .arg(repository().join("rust/Cargo.toml"))
        .output()
        .map_err(|e| format!("cargo metadata did not start: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed for {target}:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata is not JSON: {e}"))
}

pub fn run(args: &[String]) -> Result<(), String> {
    Args::read("deps", args, &[])?;
    let mut wrong = Vec::new();
    let mut packages = 0;
    let mut built = 0;
    let mut by_licence: BTreeMap<String, usize> = BTreeMap::new();
    for target in TARGETS {
        let metadata = metadata(target)?;
        match judge(&metadata) {
            Ok(graph) => {
                println!("dependencies for {target}: {} packages", graph.packages);
                if graph.packages > packages {
                    packages = graph.packages;
                    by_licence = graph.by_licence;
                }
                built = built.max(graph.built);
            }
            Err(why) => wrong.push(format!("{target}: {why}")),
        }
    }
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    println!("licences, on the largest of them ({packages} packages):");
    for (licence, count) in &by_licence {
        println!("  {count:>4}  {licence}");
    }
    println!(
        "every licence is allowed, no network package but the one client, the client, the toolkit and Android's packages only where they may be and no other toolkit, and none of {built} names built here is the Kotlin app's"
    );
    Ok(())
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
            "BSL-1.0",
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
            "BUSL-1.1",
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
    fn the_toolkit_is_only_under_the_crates_that_draw() {
        let skia = serde_json::json!({ "id": "registry:skia-safe", "name": "skia-safe", "version": "0.93.1",
            "license": "MIT", "targets": [] });
        let kit = serde_json::json!({ "id": "kit", "name": "neue-kit", "version": "0.0.0", "license": "MIT",
            "targets": [{ "name": "neue_kit" }] });
        let with = |core_uses_skia: bool| {
            let mut whole = graph(&[skia.clone(), kit.clone()]);
            whole["workspace_members"] = serde_json::json!(["core", "kit"]);
            let core_deps = if core_uses_skia { vec!["serde", "registry:skia-safe"] } else { vec!["serde"] };
            whole["resolve"] = serde_json::json!({ "nodes": [
                { "id": "core", "dependencies": core_deps },
                { "id": "kit", "dependencies": ["core", "registry:skia-safe"] },
                { "id": "serde", "dependencies": [] },
                { "id": "registry:skia-safe", "dependencies": [] },
            ] });
            whole
        };
        judge(&with(false)).expect("the kit may use it, and the core reaches the kit's only by being used");
        let why = judge(&with(true)).expect_err("the core may not");
        assert!(
            why.contains("neue-core: reaches skia-safe, the toolkit, which only the crates that draw may"),
            "{why}"
        );
        let mut unread = with(false);
        unread.as_object_mut().unwrap().remove("resolve");
        assert!(judge(&unread).unwrap_err().contains("no resolved graph"));
    }

    #[test]
    fn the_network_client_is_used_only_by_neue_net_and_reached_only_by_it_and_the_app() {
        let package = |id: &str, name: &str| {
            serde_json::json!({ "id": id, "name": name, "version": "0.0.0", "license": "MIT",
                "targets": [{ "name": name.replace('-', "_") }] })
        };
        let ureq = serde_json::json!({ "id": "registry:ureq", "name": "ureq", "version": "3.6.0",
            "license": "MIT OR Apache-2.0", "targets": [] });
        let with = |app_uses_ureq: bool, core_uses_net: bool| {
            let mut whole = graph(&[package("net", "neue-net"), package("app", "neue-app"), ureq.clone()]);
            whole["workspace_members"] = serde_json::json!(["core", "net", "app"]);
            let app = if app_uses_ureq { vec!["net", "registry:ureq"] } else { vec!["net"] };
            let core = if core_uses_net { vec!["serde", "net"] } else { vec!["serde"] };
            whole["resolve"] = serde_json::json!({ "nodes": [
                { "id": "core", "dependencies": core },
                { "id": "net", "dependencies": ["core", "registry:ureq"] },
                { "id": "app", "dependencies": app },
                { "id": "serde", "dependencies": [] },
                { "id": "registry:ureq", "dependencies": [] },
            ] });
            whole
        };
        judge(&with(false, false)).expect("neue-net uses it, and the app reaches it through neue-net");
        let why = judge(&with(true, false)).expect_err("the app may not use it itself");
        assert!(why.contains("neue-app: uses ureq itself, the network client"), "{why}");
        let why = judge(&with(false, true)).expect_err("the core may not reach it");
        assert!(why.contains("neue-core: reaches ureq, the network client"), "{why}");
        // Every other network package is refused anywhere, the network crate included.
        let tokio = serde_json::json!({ "id": "registry:tokio", "name": "tokio", "version": "1.0.0", "license": "MIT",
            "targets": [] });
        let mut whole = with(false, false);
        whole["packages"].as_array_mut().unwrap().push(tokio);
        let why = judge(&whole).expect_err("tokio is not the client");
        assert!(why.contains("tokio 1.0.0: a network package, before the stage that builds sync"), "{why}");
    }

    #[test]
    fn the_network_s_engine_is_used_only_by_neue_prior_and_reached_only_by_it_and_the_desktop_s_app() {
        let package = |id: &str, name: &str| {
            serde_json::json!({ "id": id, "name": name, "version": "0.0.0", "license": "MIT",
                "targets": [{ "name": name.replace('-', "_") }] })
        };
        let judged = |pages: &[&str], app: &[&str], android: &[&str]| {
            let mut whole = graph(&[
                package("prior", "neue-prior"),
                package("pages", "neue-pages"),
                package("app", "neue-app"),
                package("android", "neue-android"),
                package("registry:tract", "tract"),
            ]);
            whole["workspace_members"] = serde_json::json!(["core", "prior", "pages", "app", "android"]);
            whole["resolve"] = serde_json::json!({ "nodes": [
                { "id": "core", "dependencies": ["serde"] },
                { "id": "prior", "dependencies": ["core", "registry:tract"] },
                { "id": "pages", "dependencies": pages },
                { "id": "app", "dependencies": app },
                { "id": "android", "dependencies": android },
                { "id": "serde", "dependencies": [] },
                { "id": "registry:tract", "dependencies": [] },
            ] });
            judge(&whole).map(|_| ())
        };
        judged(&["core"], &["pages", "prior"], &["pages"]).expect("the desktop's app reaches it through neue-prior");
        let why = judged(&["core", "prior"], &["pages"], &["core"]).expect_err("the pages know the seam alone");
        assert!(why.contains("neue-pages: reaches tract, the engine a trained network runs on"), "{why}");
        let why = judged(&["core"], &["pages", "registry:tract"], &["pages"]).expect_err("the app hands it on");
        assert!(why.contains("neue-app: uses tract itself, the engine"), "{why}");
        let why = judged(&["core"], &["pages"], &["prior"]).expect_err("a phone trains nothing");
        assert!(why.contains("neue-android: reaches tract, the engine"), "{why}");
    }

    #[test]
    fn the_lists_are_sorted_and_single() {
        assert!(NETWORK.windows(2).all(|pair| pair[0] < pair[1]), "sorted, so a duplicate or a typo shows in review");
        assert!(TOOLKITS.windows(2).all(|pair| pair[0] < pair[1]), "sorted, so a duplicate or a typo shows in review");
        assert!(NETWORK.iter().all(|name| !TOOLKITS.contains(name)), "a package is refused for one reason");
        assert!(
            CHOSEN.iter().all(|name| !TOOLKITS.contains(name) && !NETWORK.contains(name)),
            "the chosen is not refused"
        );
        assert!(CLIENT.iter().all(|name| NETWORK.contains(name)), "the client is a network package, allowed by place");
        assert!(CLIENT_USER.iter().all(|name| NETWORKED.contains(name)), "what uses the client reaches it");
        assert!(
            ANDROID_USER.iter().all(|name| ANDROID_REACH.contains(name)),
            "what uses Android's packages reaches them"
        );
        assert!(ANDROID.iter().all(|name| refused(name).is_none()), "Android's packages are allowed by place");
        assert!(ANDROID_USER.iter().all(|name| DRAWING.contains(name)), "the Android app draws");
        assert!(ENGINE.windows(2).all(|pair| pair[0] < pair[1]), "sorted, so a typo shows in review");
        assert!(ENGINE_USER.iter().all(|name| TRAINED.contains(name)), "what uses the engine reaches it");
        assert!(ENGINE.iter().all(|name| refused(name).is_none()), "the engine is allowed by place");
    }

    #[test]
    fn android_s_packages_are_used_only_by_the_android_app() {
        let package = |id: &str, name: &str| {
            serde_json::json!({ "id": id, "name": name, "version": "0.0.0", "license": "MIT",
                "targets": [{ "name": name.replace('-', "_") }] })
        };
        let activity = serde_json::json!({ "id": "registry:android-activity", "name": "android-activity",
            "version": "0.6.1", "license": "MIT OR Apache-2.0", "targets": [] });
        let winit = serde_json::json!({ "id": "registry:winit", "name": "winit", "version": "0.30.13",
            "license": "Apache-2.0", "targets": [] });
        let with = |host_uses_activity: bool| {
            let mut whole = graph(&[
                package("android", "neue-android"),
                package("app", "neue-app"),
                package("host", "neue-host"),
                activity.clone(),
                winit.clone(),
            ]);
            whole["workspace_members"] = serde_json::json!(["core", "android", "app", "host"]);
            let host = if host_uses_activity { vec!["core", "registry:android-activity"] } else { vec!["core"] };
            whole["resolve"] = serde_json::json!({ "nodes": [
                { "id": "core", "dependencies": ["serde"] },
                { "id": "android", "dependencies": ["host", "registry:android-activity"] },
                { "id": "app", "dependencies": ["host", "registry:winit"] },
                { "id": "host", "dependencies": host },
                { "id": "serde", "dependencies": [] },
                { "id": "registry:winit", "dependencies": ["registry:android-activity"] },
                { "id": "registry:android-activity", "dependencies": [] },
            ] });
            whole
        };
        judge(&with(false)).expect("the Android app uses it, and the desktop's window reaches it only through winit");
        let why = judge(&with(true)).expect_err("the host may not");
        assert!(why.contains("neue-host: reaches android-activity, Android's own packages"), "{why}");
    }

    /// `cargo metadata`'s answer for a graph, as far as the rules read it.
    fn graph(extra: &[Value]) -> Value {
        let mut packages = vec![
            serde_json::json!({ "id": "core", "name": "neue-core", "version": "0.0.0", "license": "MIT",
                "targets": [{ "name": "neue_core" }] }),
            serde_json::json!({ "id": "serde", "name": "serde", "version": "1.0.0", "license": "MIT OR Apache-2.0",
                "targets": [{ "name": "serde" }] }),
        ];
        packages.extend(extra.iter().cloned());
        let members: Vec<&str> =
            packages.iter().filter_map(|package| package["id"].as_str()).filter(|id| *id != "serde").collect();
        serde_json::json!({ "packages": packages, "workspace_members": members })
    }

    #[test]
    fn a_graph_is_refused_for_each_thing_wrong_in_it_and_every_one_is_said() {
        let passes = judge(&graph(&[])).expect("nothing wrong in it");
        assert_eq!((passes.packages, passes.built), (2, 2));

        let dependency = |name: &str, licence: &str| {
            serde_json::json!({ "id": format!("registry:{name}"), "name": name, "version": "1.0.0",
                "license": licence, "targets": [] })
        };
        // Each is a dependency, not a member: the rules read the whole graph.
        let wrong = [
            (dependency("tokio", "MIT"), "tokio 1.0.0: a network package, before the stage that builds sync"),
            (
                dependency("vello", "Apache-2.0"),
                "vello 1.0.0: a UI toolkit or a part of one, other than the one chosen",
            ),
            (
                dependency("slint", "GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0"),
                "slint 1.0.0: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 is not met by the allowed licences",
            ),
            (dependency("copyleft", "GPL-3.0-only"), "copyleft 1.0.0: GPL-3.0-only is not met"),
            (dependency("garbled", "MIT OR"), "garbled 1.0.0: the licence expression \"MIT OR\" cannot be read"),
        ];
        for (package, said) in &wrong {
            let why = judge(&graph(std::slice::from_ref(package))).expect_err(said);
            assert!(why.contains(said), "{why}");
        }
        let mut nameless = dependency("nameless", "MIT");
        nameless.as_object_mut().unwrap().remove("license");
        assert!(
            judge(&graph(std::slice::from_ref(&nameless)))
                .unwrap_err()
                .contains("nameless 1.0.0: no licence expression")
        );
        // A program of this workspace's own named for the Kotlin app, whatever its package is called.
        let program = serde_json::json!({ "id": "viewer", "name": "viewer", "version": "0.0.0", "license": "MIT",
            "targets": [{ "name": "NeueMasterTool" }] });
        let why = judge(&graph(std::slice::from_ref(&program))).unwrap_err();
        assert!(why.contains("viewer: \"NeueMasterTool\" is one of the Kotlin app's names"), "{why}");

        // All at once: nothing hides behind the first.
        let mut all: Vec<Value> = wrong.iter().map(|(package, _)| package.clone()).collect();
        all.extend([nameless, program]);
        let why = judge(&graph(&all)).unwrap_err();
        assert_eq!(why.lines().count(), 1 + 8, "the slint line twice, for its licence and for what it is: {why}");
        for (_, said) in &wrong {
            assert!(why.contains(said), "{why}");
        }
        // A graph of nothing is refused, never passed.
        assert!(judge(&serde_json::json!({ "packages": [], "workspace_members": [] })).is_err());
        assert!(judge(&serde_json::json!({})).is_err());
    }
}
