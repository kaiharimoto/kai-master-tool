//! `core/ai/code/CodeTools.kt`: Ai's code as tools, their specs and which only look, and this device's admissions, by
//! the package file's hash: a file changed by a byte, or a record copied from another device, never counts here.
//!
//! Parity lanes: `ai-catalogue` (the specs), `ai-code` (the admissions).

use crate::ai::memory::ai_memory;
use crate::ai::tool_spec::{ToolGroup, ToolSpec, schema};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::sync::sha256;

use super::admission::{self, Admission};
use super::code_package;

/// `CodeTools.json`.
const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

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

/// `CodeTools.admittedPath(deck)`: this device's admissions, never synced.
#[must_use]
pub fn admitted_path(deck: &str) -> String {
    format!("brain/{}/admitted.json", ai_memory::safe_id(deck))
}

/// `CodeTools.hash(packageFile)`.
#[must_use]
pub fn hash(package_file: &str) -> String {
    sha256::hex_text(package_file)
}

/// `CodeTools.readAdmitted(text)`.
#[must_use]
pub fn read_admitted(text: Option<&str>) -> Map<String, Admission> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or(Map(Vec::new()))
}

/// `CodeTools.writeAdmitted(m)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn write_admitted(m: &Map<String, Admission>) -> Result<String, Failure> {
    kotlinx::encode(m, &JSON)
}

/// `CodeTools.admittedHere(records, packageFile)`: the admission recorded for its exact text, and passed; and not one made on
/// nothing before that was refused ([`admission::on_nothing`]), whose package `code_admit` judges again.
#[must_use]
pub fn admitted_here<'a>(records: &'a Map<String, Admission>, package_file: &str) -> Option<&'a Admission> {
    let key = hash(package_file);
    records.0.iter().find(|(k, _)| *k == key).map(|(_, a)| a).filter(|a| {
        let kind = || code_package::read(Some(package_file)).map(|p| p.kind);
        a.passed() && !admission::on_nothing(a, kind().as_deref())
    })
}

/// `CodeTools.vouchesHere(records, packageFile)`: whether a number it answers may prove anything on this device: admitted here,
/// and its own number checked.
#[must_use]
pub fn vouches_here(records: &Map<String, Admission>, package_file: &str) -> bool {
    admitted_here(records, package_file).is_some_and(admission::vouches)
}
