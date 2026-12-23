//! `.github/workflows/rust.yml` runs on a pull request for exactly the paths it runs on for a push.
//!
//! The two lists were once written apart and drifted: a pull request that changed only the Kotlin lines the data
//! wall is pinned to ran nothing.

use std::fs;
use std::path::Path;

/// The paths listed under `on.<event>.paths`, in order, read as text: a workflow's triggers are a small, fixed shape.
fn paths(workflow: &str, event: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_event = false;
    let mut in_paths = false;
    for line in workflow.lines() {
        let indent = line.len() - line.trim_start_matches(' ').len();
        let words = line.trim_start_matches(' ');
        if words.is_empty() || words.starts_with('#') {
            continue;
        }
        if indent <= 2 {
            in_event = indent == 2 && words == format!("{event}:");
            in_paths = false;
        } else if in_event && indent == 4 {
            in_paths = words == "paths:";
        } else if in_paths && indent == 6 {
            let item = words.strip_prefix("- ").expect("a list item");
            out.push(item.trim_matches('\'').to_string());
        }
    }
    out
}

#[test]
fn a_pull_request_runs_for_the_paths_a_push_does() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.github/workflows/rust.yml");
    let workflow = fs::read_to_string(&file).expect("the workflow");
    let push = paths(&workflow, "push");
    let pull_request = paths(&workflow, "pull_request");
    for held in ["rust/**", "fixtures/**", "app/**", ".github/workflows/rust.yml"] {
        assert!(push.iter().any(|path| path == held), "the push list was read, and has {held}: {push:?}");
    }
    assert_eq!(pull_request, push);
}

#[test]
fn the_reader_takes_each_events_own_list() {
    let workflow = "\
on:
  push:
    branches:
      - main
    paths:
      - 'a/**'
      # a note
      - 'b'
  pull_request:
    paths:
      - 'a/**'
  workflow_dispatch:

jobs:
  x:
    steps:
      - run: true
";
    assert_eq!(paths(workflow, "push"), ["a/**", "b"]);
    assert_eq!(paths(workflow, "pull_request"), ["a/**"]);
    assert!(paths(workflow, "workflow_dispatch").is_empty());
}
