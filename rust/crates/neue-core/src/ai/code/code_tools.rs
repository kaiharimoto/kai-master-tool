//! `core/ai/code/CodeTools.kt`, borrowed for the catalogue: Ai's code as tools, their specs and which only look. The
//! admissions they keep are W.4's, later. `CodePackage.KINDS` is borrowed too ([`super::code_package`]).
//!
//! Parity lane: `ai-catalogue`.

use crate::ai::tool_spec::{ToolGroup, ToolSpec, schema};

use super::code_package;

const DECK: &str = "A deck's id, or 'open' for the builder's deck (the default)";

fn propose() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "code_propose",
        &["Asks the app to admit a workbench file of the open world as a package of the deck's code library: `path` holds ", "`function main(args, ygo)` answering {lines, answer, claims}, and `<path without .js>.test.js` its tests ", "(ygo.test.case / eq / near / throws / seeded). The app runs the gates itself — the tests twice, real tests ", "against the app's own maths, mutants, a number checked a second way, the output's shape — then a critic reads it and may ", "veto it; the app says which passed. ", "A new version each time; an admitted one is used by code_run and mounted in the deck's worlds."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
            b.string("path", "The workbench file: its main", true);
            b.string("name", "The package's name: letters, digits and _, starting with a letter", true);
            b.enumeration("kind", "What it answers", code_package::KINDS, true);
            b.string("summary", "What it answers, in one sentence", true);
            b.string("example", "Arguments main takes, as JSON, for the gates that need an answer; default {}", false);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn run() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "code_run",
        &["Runs an admitted package of the deck's code library on `args` (JSON), shut in and deterministic, within the ", "World's time limit: its lines and answer. Only a package admitted on this device runs: code_admit admits one ", "that arrived from another device."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
            b.string("name", "The package", true);
            b.string("args", "Its arguments as JSON; default {}", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn admit() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "code_admit",
        &["Admits the deck's package in use on this device — one that arrived from another device, or whose admission here ", "was lost: the app runs the gates here, then a critic reads it and may veto it. Nothing changes but this device's record."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
            b.string("name", "The package", true);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn list() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "code_list",
        "The deck's code library: each package, its version in use, its kind and summary, and whether it is admitted on this device.",
        schema(|b| {
            b.string("deck_id", DECK, false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn apply() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "code_apply",
        &["Puts an admitted package's answer where it belongs (W.4e), marked as Ai's code: a target's end board into the ", "goldfish's targets and its preset into the Mapper's (yours, beside the person's); a classifier's classes kept as a ", "reading of its own, shown on Prep labelled Ai's code — never in the event's odds or the practice record."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
            b.string("name", "The package: a target or a classifier", true);
            b.string("args", "Its arguments as JSON; default {}", false);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

/// `CodeTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![propose(), run(), admit(), list(), apply()]
}

/// `CodeTools.reading`: the tools that only look.
#[must_use]
pub fn reading() -> Vec<String> {
    crate::ai::ai_tools::names_of(&[run(), list()])
}
