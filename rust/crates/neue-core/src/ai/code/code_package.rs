//! `core/ai/code/CodePackage.kt`: Ai's own code for a deck, one immutable file a version, with the manifest that names
//! the version in use. Only a package admitted on this device runs; the admission a file carries never counts.
//!
//! Parity lane: `ai-code`.

use crate::ai::memory::ai_memory;
use crate::ai::units;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;

use super::admission::Admission;

/// `CodePackage.KINDS`.
pub const KINDS: &[&str] = &["instrument", "evaluator", "classifier", "prior", "target", "agent"];

/// `CodePaths.FOLDER`.
pub const FOLDER: &str = "code";

/// `CodeCodec.json`.
const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

kotlinx_class! {
    /// `CodePackage`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CodePackage {
        /// `name`.
        "name" => pub name: String,
        /// `version`.
        "version" => pub version: i32,
        /// `kind`: one of [`KINDS`].
        "kind" => pub kind: String,
        /// `summary`.
        "summary" => pub summary: String,
        /// `main`.
        "main" => pub main: String,
        /// `tests`.
        "tests" => pub tests: String,
        /// `example`: a sample of the arguments `main` takes.
        "example" => pub example: String = "{}".to_string(),
        /// `deckPrint`.
        "deckPrint" => pub deck_print: String = String::new(),
        /// `library`.
        "library" => pub library: String = String::new(),
        /// `admitted`.
        "admitted" => pub admitted: Option<Admission> = None,
        /// `parent`.
        "parent" => pub parent: Option<i32> = None,
        /// `why`.
        "why" => pub why: String = String::new(),
        /// `by`.
        "by" => pub by: String = "ai".to_string(),
        /// `model`: the model that wrote it.
        "model" => pub model: String = String::new(),
        /// `at`.
        "at" => pub at: i64 = 0,
    }
}

kotlinx_class! {
    /// `CodeManifest`: which version of each package is in use.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CodeManifest {
        /// `inUse`.
        "inUse" => pub in_use: Map<String, i32> = Map(Vec::new()),
    }
}

/// `CodePackage.validName(n)`: letters, digits and `_`, starting with a letter, at most forty.
#[must_use]
pub fn valid_name(n: &str) -> bool {
    let all = units(n);
    all.len() <= 40
        && all.first().is_some_and(|c| kotlin::is_letter_code_point(u32::from(*c)))
        && all.iter().all(|c| kotlin::is_letter_or_digit(*c) || *c == u16::from(b'_'))
}

/// `CodePaths.dir(deck)`.
#[must_use]
pub fn dir(deck: &str) -> String {
    format!("{FOLDER}/{}", ai_memory::safe_id(deck))
}

/// `CodePaths.version(deck, name, version)`.
#[must_use]
pub fn version(deck: &str, name: &str, version: i32) -> String {
    format!("{}/{name}@{version}.json", dir(deck))
}

/// `CodePaths.manifest(deck)`.
#[must_use]
pub fn manifest(deck: &str) -> String {
    format!("{}/manifest.json", dir(deck))
}

/// `CodeCodec.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<CodePackage> {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok())
}

/// `CodeCodec.write(p)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn write(p: &CodePackage) -> Result<String, Failure> {
    kotlinx::encode(p, &JSON)
}

/// `CodeCodec.manifest(text)`: none when it is written and does not read.
#[must_use]
pub fn read_manifest(text: Option<&str>) -> Option<CodeManifest> {
    match text.filter(|t| !kotlin::is_blank(t)) {
        None => Some(CodeManifest { in_use: Map(Vec::new()) }),
        Some(t) => kotlinx::decode(t, &JSON).ok(),
    }
}

/// `CodeCodec.write(m)`.
#[must_use]
pub fn write_manifest(m: &CodeManifest) -> String {
    kotlinx::encode(m, &JSON).unwrap_or_default()
}

/// `CodeCodec.refusal(p, exists, deck)`: why it may not be written, a new version only, never over one that exists.
#[must_use]
pub fn refusal(p: &CodePackage, exists: impl Fn(&str) -> bool, deck: &str) -> Option<String> {
    if !valid_name(&p.name) {
        return Some("A package's name is letters, digits and _, starting with a letter.".to_string());
    }
    if !KINDS.contains(&p.kind.as_str()) {
        return Some(format!("A package is one of {}.", KINDS.join(", ")));
    }
    exists(&version(deck, &p.name, p.version)).then(|| {
        let next = p.version.wrapping_add(1);
        format!("{}@{} exists already: a version is never written over. Propose {next}.", p.name, p.version)
    })
}
