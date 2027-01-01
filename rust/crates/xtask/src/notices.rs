//! The notices that go with the app: who wrote each thing that is built into it, and the licence they give it under.
//!
//! What it holds is read, not kept by hand. The packages are the ones `neue-app` and `neue-android` reach on each system the
//! preview ships on ([`TARGETS`]), and each one's words are the files it was published with. What no package says is in
//! `packaging/licences`, a file for each by its name: Skia and the libraries inside its build, and the fonts.
//!
//! `cargo xtask notices` writes `packaging/THIRD-PARTY.txt`, and `--check` fails when it is not what would be written, so a
//! dependency added or raised takes its notice with it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::args::{Args, Takes};
use crate::deps::{TARGETS, metadata};
use crate::repository;

/// What is shipped: the desk's program and Android's library.
const SHIPPED: [&str; 2] = ["neue-app", "neue-android"];

/// The beginnings, in capitals, of the names a package's licence files have.
const NAMES: [&str; 5] = ["LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"];

/// A package that is shipped.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Package {
    name: String,
    version: String,
    licence: String,
    authors: Vec<String>,
    folder: PathBuf,
}

/// The packages `metadata`'s graph builds into what is shipped: reached from it by ordinary dependencies, a build's own
/// tools and the tests' left out, this workspace's crates followed and not listed.
fn shipped(metadata: &Value) -> Result<BTreeSet<Package>, String> {
    let packages = metadata["packages"].as_array().ok_or("cargo metadata names no packages")?;
    let nodes = metadata["resolve"]["nodes"].as_array().ok_or("cargo metadata has no resolved graph to read")?;
    let members: BTreeSet<&str> =
        metadata["workspace_members"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let by_id: BTreeMap<&str, &Value> = packages.iter().filter_map(|p| Some((p["id"].as_str()?, p))).collect();
    let node: BTreeMap<&str, &Value> = nodes.iter().filter_map(|n| Some((n["id"].as_str()?, n))).collect();
    let mut left: Vec<&str> = by_id
        .iter()
        .filter(|(id, package)| members.contains(*id) && SHIPPED.iter().any(|name| package["name"] == *name))
        .map(|(id, _)| *id)
        .collect();
    let mut seen: BTreeSet<&str> = left.iter().copied().collect();
    let mut found = BTreeSet::new();
    while let Some(id) = left.pop() {
        let package = by_id.get(id).ok_or_else(|| format!("{id} is in the graph and not among the packages"))?;
        let text = |key: &str| package[key].as_str().unwrap_or_default().to_string();
        if !members.contains(id) {
            let manifest = PathBuf::from(text("manifest_path"));
            found.insert(Package {
                name: text("name"),
                version: text("version"),
                licence: text("license"),
                authors: package["authors"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(named)
                    .collect(),
                folder: manifest.parent().ok_or("a manifest in no folder")?.to_path_buf(),
            });
        }
        for dep in node.get(id).and_then(|n| n["deps"].as_array()).into_iter().flatten() {
            let ordinary = dep["dep_kinds"].as_array().is_some_and(|kinds| kinds.iter().any(|k| k["kind"].is_null()));
            if let Some(to) = dep["pkg"].as_str()
                && ordinary
                && seen.insert(to)
            {
                left.push(to);
            }
        }
    }
    Ok(found)
}

/// An author without the address some give: a notice names people, and need not hand their addresses on.
fn named(author: &str) -> String {
    author.split(" <").next().unwrap_or(author).to_string()
}

/// A file's words with one kind of line's end and none left over, so the same licence reads the same wherever it is from.
fn words(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().map(neue_core::kotlin::trim_end).collect();
    Ok(lines.join("\n").trim_matches('\n').to_string())
}

/// A package's folders whose licences are of nothing that is built.
const ASIDE: [&str; 5] = ["tests", "test", "testdata", "examples", "benches"];

/// The licence files `package` was published with, by name: its own, and further in those of the work of others that it is built with (the
/// C of `whisper.cpp` and of `QuickJS` lies in a crate whose own licence says nothing of it).
fn files(package: &Package) -> Result<Vec<PathBuf>, String> {
    let read = |folder: &Path| {
        fs::read_dir(folder).map_err(|e| format!("{} {}: {e} (cargo fetch brings it)", package.name, package.version))
    };
    let (mut files, mut folders) = (Vec::new(), vec![package.folder.clone()]);
    while let Some(folder) = folders.pop() {
        for path in read(&folder)?.filter_map(|entry| Some(entry.ok()?.path())) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                // A build for Android unpacks Skia's sources beside the crate that asks for them: no part of what was published, and named by
                // the words this app keeps of Skia itself (`packaging/licences`).
                let unpacked = package.name == "skia-bindings" && name.starts_with("skia-m");
                if !unpacked && !ASIDE.contains(&name.as_str()) {
                    folders.push(path);
                }
            } else if NAMES.iter().any(|begins| name.to_uppercase().starts_with(begins))
                && !path.extension().is_some_and(|kind| ["rs", "go", "py", "c", "h"].iter().any(|code| kind == *code))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Whether the words in a file called `file` are of a licence Neue takes a work under, which is offered under `licence`: of a choice, the
/// GPL is never the one.
fn taken(licence: &str, file: &str) -> bool {
    let choice = licence.contains(" OR ") && ["MIT", "Apache-2.0"].iter().any(|own| licence.contains(own));
    !(choice && file.to_uppercase().contains("GPL"))
}

/// The whole of the notices: each text once, under everything it is given for.
fn notices(packages: &BTreeSet<Package>, kept: &Path) -> Result<String, String> {
    let mut under: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut silent = Vec::new();
    let mut others: Vec<PathBuf> = fs::read_dir(kept)
        .map_err(|e| format!("{}: {e}", kept.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect();
    others.sort();
    let mut names = Vec::new();
    for file in &others {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        under.entry(words(file)?).or_default().insert(name.clone());
        names.push(name);
    }
    for package in packages {
        let called = format!("{} {}", package.name, package.version);
        let files = files(package)?;
        if !files.iter().any(|file| file.parent() == Some(package.folder.as_path())) {
            silent.push(package);
        }
        for file in files {
            if taken(&package.licence, &file.file_name().unwrap_or_default().to_string_lossy()) {
                under.entry(words(&file)?).or_default().insert(called.clone());
            }
        }
    }
    let mut out = String::from(
        "What Neue is built with\n\nNeue Master Tool is free software under the MIT licence. It holds the work of the people named here, each under\n\
         the licence that stands below their work's name. Where a work offers a choice, Neue takes the MIT licence or the\n\
         Apache License 2.0.\n\nThis file is written by `cargo xtask notices`.\n\n",
    );
    let _ = writeln!(out, "Libraries and fonts: {}.\n\nPackages:\n", names.join(", "));
    for package in packages {
        let _ = writeln!(out, "  {} {} ({})", package.name, package.version, package.licence);
    }
    if !silent.is_empty() {
        out.push_str("\nPublished without a file of its licence's words, which are those of the licence named:\n\n");
        for package in silent {
            let by = if package.authors.is_empty() { "its authors".to_string() } else { package.authors.join(", ") };
            let _ = writeln!(out, "  {} {}, by {by} ({})", package.name, package.version, package.licence);
        }
    }
    let mut texts: Vec<(&String, &BTreeSet<String>)> = under.iter().collect();
    texts.sort_by_key(|(_, whose)| whose.first());
    for (text, whose) in texts {
        let whose: Vec<&str> = whose.iter().map(String::as_str).collect();
        let _ = write!(out, "\n{}\n{}\n\n{text}\n", "=".repeat(100), whose.join(", "));
    }
    Ok(out)
}

/// `cargo xtask notices [--check]`.
pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("notices", args, &[("--check", Takes::Nothing)])?;
    let packaging = repository().join("rust/packaging");
    let mut packages = BTreeSet::new();
    for target in TARGETS {
        packages.extend(shipped(&metadata(target)?)?);
    }
    let text = notices(&packages, &packaging.join("licences"))?;
    let file = packaging.join("THIRD-PARTY.txt");
    if args.has("--check") {
        let held = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if held.replace("\r\n", "\n") != text {
            return Err("packaging/THIRD-PARTY.txt is not what is shipped now: run `cargo xtask notices`".to_string());
        }
    } else {
        fs::write(&file, &text).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    println!("notices: {} packages, {} KB", packages.len(), text.len() / 1024);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_shipped_is_what_ordinary_dependencies_reach() {
        let package = |name: &str| {
            serde_json::json!({ "id": name, "name": name, "version": "1.0.0", "license": "MIT",
                "authors": ["Some One <someone@example.org>"], "manifest_path": format!("/r/{name}/Cargo.toml") })
        };
        let dep = |to: &str, kind: Value| serde_json::json!({ "pkg": to, "dep_kinds": [{ "kind": kind }] });
        let packages = ["neue-app", "neue-core", "xtask", "a", "b", "c", "d"].map(package);
        let graph = serde_json::json!({
            "packages": packages,
            "workspace_members": ["neue-app", "neue-core", "xtask"],
            "resolve": { "nodes": [
                { "id": "neue-app", "deps": [dep("neue-core", Value::Null), dep("c", "build".into())] },
                { "id": "neue-core", "deps": [dep("a", Value::Null), dep("d", "dev".into())] },
                { "id": "a", "deps": [dep("b", Value::Null), dep("a", Value::Null)] },
                { "id": "xtask", "deps": [dep("c", Value::Null)] },
            ] },
        });
        let found = shipped(&graph).expect("read");
        assert_eq!(found.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(found.first().expect("a").authors, ["Some One"], "an address is not handed on");
    }

    #[test]
    fn a_text_stands_once_under_everything_it_is_given_for() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let make = |path: &str, text: &str| {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().expect("a folder")).expect("made");
            fs::write(path, text).expect("written");
        };
        make("kept/A font.txt", "Its own words\n");
        make("a/LICENSE-MIT", "The same words  \r\n");
        make("b/licence.md", "The same words\n\n");
        make("b/src.rs", "code");
        // The work of others inside it: what lies in a test of theirs is built into nothing.
        make("b/deep/engine/LICENSE", "The engine's words\n");
        make("b/tests/LICENSE", "code of a test");
        make("c/engine/COPYING", "Of the engine in c\n");
        make("c/Cargo.toml", "");
        let package = |name: &str| Package {
            name: name.into(),
            version: "1.0.0".into(),
            licence: "MIT".into(),
            authors: vec!["Some One".into()],
            folder: dir.path().join(name),
        };
        let packages = ["a", "b", "c"].map(package).into_iter().collect();
        let text = notices(&packages, &dir.path().join("kept")).expect("written");
        assert_eq!(text.matches("The same words").count(), 1);
        assert!(text.contains("a 1.0.0, b 1.0.0\n\nThe same words\n") && text.contains("A font\n\nIts own words\n"));
        assert!(text.contains("b 1.0.0\n\nThe engine's words\n") && text.contains("c 1.0.0\n\nOf the engine in c\n"));
        assert!(text.contains("  c 1.0.0, by Some One (MIT)") && !text.contains("code"), "{text}");
    }

    /// A font is no package: whoever takes one in puts its words beside the others'.
    #[test]
    fn every_font_that_is_built_in_has_its_words() {
        let kept = repository().join("rust/packaging/licences");
        let mut read = 0;
        for of in ["app/table/src/commonMain/composeResources/font", "app/neue/src/commonMain/composeResources/font"] {
            for entry in fs::read_dir(repository().join(of)).expect("the fonts") {
                let file = entry.expect("one").file_name().to_string_lossy().into_owned();
                let family = file.trim_start_matches("slide_").trim_start_matches("guide_");
                let name = match family.split('_').next().expect("a family") {
                    "instrumentsans" => "Instrument Sans",
                    "inter" => "Inter",
                    "jetbrainsmono" => "JetBrains Mono",
                    "bebas" => "Bebas Neue",
                    "oswald" => "Oswald",
                    "playfair" => "Playfair Display",
                    "marker" => "Permanent Marker",
                    other => panic!("{file}: put the words of {other} into packaging/licences, and its name here"),
                };
                assert!(kept.join(format!("{name}.txt")).is_file(), "{file}: {name}");
                read += 1;
            }
        }
        assert!(read >= 14, "{read}");
    }

    #[test]
    fn of_a_choice_the_words_of_the_one_not_taken_are_left_out() {
        let both = "Apache-2.0 OR GPL-2.0-only";
        assert!(taken(both, "LICENSE-APACHE") && !taken(both, "LICENSE-GPLv2"));
        assert!(taken("GPL-2.0-only", "LICENSE-GPLv2"), "with no choice they would stand");
    }

    /// Every package of the desktop's carries them.
    #[test]
    fn the_desktops_packages_carry_the_notices() {
        let packaging = [
            "rust/packaging/app/linux/package.sh",
            "rust/packaging/app/macos/package.sh",
            "rust/packaging/app/windows/package.ps1",
            "rust/packaging/app/windows/neue.wxs",
        ];
        for of in packaging {
            let text = fs::read_to_string(repository().join(of)).expect("a script");
            assert!(text.contains("THIRD-PARTY.txt"), "{of}");
        }
    }

    /// The APK carries the very file the desktop's packages do: copied at every build, before anything of it is put together.
    #[test]
    fn the_apk_carries_the_notices() {
        let gradle = repository().join("rust/crates/neue-android/apk/build.gradle.kts");
        let gradle = fs::read_to_string(gradle).expect("the APK's build");
        for line in [
            "val noticeAssets = layout.buildDirectory.dir(\"noticeAssets\")",
            "    sourceSets[\"main\"].assets.srcDir(noticeAssets)",
            "    from(workspace.resolve(\"packaging/THIRD-PARTY.txt\"))",
            "    into(noticeAssets.map { it.dir(\"licences\") })",
            "tasks.named(\"preBuild\") { dependsOn(keepOwnNames, copyScene, copyNotices) }",
        ] {
            assert!(gradle.lines().any(|of| of == line), "no longer there: {line}");
        }
        assert!(
            fs::metadata(repository().join("rust/packaging/THIRD-PARTY.txt")).is_ok_and(|file| file.len() > 100_000)
        );
    }
}
