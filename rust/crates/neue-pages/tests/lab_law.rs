//! The harness lab's laws (`LabLawTest`, `docs/harness/LAB.md` §2): the shipped way never names the lab or a variant, only the
//! lab edits a run's history, Ai can neither start, read nor grade a trial, and the budget, the pick and the Keep are the
//! person's tap alone.

use std::fs;
use std::path::{Path, PathBuf};

use neue_core::ai::ai_tools;
use neue_core::input::desk_shortcuts::DeskAction;

/// What the shipped app is made of: every source of every crate but the tools' own and the tests.
fn sources() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (mut out, mut folders) = (Vec::new(), Vec::new());
    for one in fs::read_dir(&crates).expect("the crates").flatten() {
        if !["neue-lanes", "neue-parity", "xtask", "neue-specimen"].iter().any(|t| one.file_name() == **t) {
            folders.push(one.path().join("src"));
        }
    }
    while let Some(folder) = folders.pop() {
        for one in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path: PathBuf = one.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let name = path.strip_prefix(&crates).expect("inside").to_string_lossy().replace('\\', "/");
                out.push((name, fs::read_to_string(&path).expect("read")));
            }
        }
    }
    assert!(out.len() > 500, "{} sources", out.len());
    out
}

/// The lab itself.
fn is_labs(name: &str) -> bool {
    name.starts_with("neue-pages/src/lab/") || name.starts_with("neue-core/src/ai/lab/")
}

/// The files that say one of `words`, but for the lab's and those of `allowed`.
fn say(words: &[&str], allowed: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (name, text) in sources() {
        if !is_labs(&name) && !allowed.contains(&name.as_str()) && words.iter().any(|w| text.contains(w)) {
            found.push(name);
        }
    }
    found
}

#[test]
fn the_shipped_way_never_names_the_lab() {
    let names = [
        "ai::lab",
        "HarnessVariant",
        "lab_prompt",
        "lab_book",
        "lab_history",
        "lab_verify",
        "lab_facts",
        "::lab::",
        "Labs",
    ];
    // Its module, its tick, the app that opens and shuts it, the policy its reads go by, its windows, the
    // memory guard, which waits for a trial, and what Claude at the
    // person's desk reads of it.
    let allowed = [
        "neue-core/src/ai/mod.rs",
        "neue-pages/src/shell/mod.rs",
        "neue-app/src/main.rs",
        "neue-pages/src/tools/policy.rs",
        "neue-pages/src/ai/hands.rs",
        "neue-host/src/guard.rs",
        "neue-pages/src/ai/lab/mod.rs",
        "neue-pages/src/ai/lab/pick.rs",
        "neue-pages/src/pages/settings/lab.rs",
        "neue-core/src/operator/operator_lock.rs",
        "neue-core/src/operator/operator_tools.rs",
        "neue-operator/src/operate/lab.rs",
    ];
    let found = say(&names, &allowed);
    let words_alone = |name: &String| {
        // What only says where it came from, and names it in a comment.
        let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)).expect("read");
        let code =
            text.lines().filter(|l| !neue_core::kotlin::trim_start(l).starts_with("//")).collect::<Vec<_>>().join("\n");
        // Android's shell shuts it as its activity goes for good, as the desk's app does, and may name nothing else of it.
        let code = if name == "neue-android/src/shell.rs" { code.replace("neue_pages::lab::shut(", "") } else { code };
        names.iter().any(|n| code.contains(n))
    };
    let found: Vec<String> = found.into_iter().filter(words_alone).collect();
    assert!(found.is_empty(), "the lab named outside the lab: {found:?}");
}

#[test]
fn only_the_lab_edits_a_runs_history() {
    let found = say(&["shorten = Some", "shorten: Some"], &["neue-core/src/ai/agent_loop.rs"]);
    assert!(found.is_empty(), "a run's history edited outside the lab: {found:?}");
}

#[test]
fn ai_can_neither_start_read_nor_grade_a_trial() {
    for tool in ai_tools::all() {
        assert!(!tool.name.split('_').any(|w| w == "lab") && !tool.name.contains("trial"), "{}", tool.name);
    }
    for action in DeskAction::ENTRIES {
        assert!(!action.name().split('_').any(|w| ["LAB", "LABS", "TRIAL"].contains(&w)), "{}", action.name());
    }
}

#[test]
fn the_budget_the_pick_and_the_keep_are_the_persons_tap_alone() {
    // The settings' section sets the budget; the World's editor keeps a draft of its own.
    let allowed = ["neue-pages/src/pages/settings/lab.rs"];
    let found = say(&["set_budget("], &allowed);
    assert!(found.is_empty(), "the person's alone, called from elsewhere: {found:?}");
    // The dialog the person picks in, and the module it stands in.
    let allowed =
        ["neue-pages/src/ai/lab/mod.rs", "neue-pages/src/ai/lab/pick.rs", "neue-pages/src/pages/world/mod.rs"];
    let found = say(&[".keep_draft(", ".undo_draft(", "labs.pick("], &allowed);
    assert!(found.is_empty(), "the person's alone, called from elsewhere: {found:?}");
}
