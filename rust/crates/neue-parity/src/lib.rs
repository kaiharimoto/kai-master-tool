//! Kotlin's answers, and the comparison that holds the Rust port to them.
//!
//! The Kotlin app is the behavioural reference for the rewrite (`docs/perf/RUST-PLAN.md` §1, "One rule source").
//! `ParityFixturesTest` in `app/core` computes each lane's cases by calling the real Kotlin code on synthetic inputs
//! written in its own source, and writes them to `fixtures/parity/`. This crate reads the same files: it checks the
//! folder is whole ([`verify`]), runs a lane against a Rust implementation ([`run_lane`]) and says where the two
//! differ ([`diff`]).
//!
//! Three things keep a green result from meaning nothing:
//!
//! - **Counts.** A lane is refused when it is empty or when its file holds a different number of cases from the
//!   manifest, and [`LaneOutcome::compared`] says how many cases were really compared.
//! - **Hashes.** Every file is checked against the manifest's SHA-256 before it is read, and a file the manifest
//!   does not name is refused, so nothing is added by hand.
//! - **A negative control.** [`control::corrupted_copy`] writes a folder with one expectation changed and its hash
//!   made right again; a lane's runner must go red on it.
//!
//! Values are compared parsed, never as text ([`diff`]): two documents that differ only in key order or spacing are
//! equal, and a number is equal only to the same kind of number.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use serde::de::{self, DeserializeOwned, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub mod control;
pub mod hurt;
mod rewrite;
mod words;

pub use rewrite::{Written, changes, rewrite};
pub use words::{Kept, Words, summed};

/// The fixture format this crate reads. The exporter writes the same number in the manifest.
pub const FORMAT: u32 = 1;

/// Names the folder to read instead of the committed one: CI points it at a fresh export from Kotlin at HEAD.
pub const DIR_ENV: &str = "NEUE_PARITY_FIXTURES";

/// The manifest's file name inside a fixture folder.
pub const MANIFEST: &str = "manifest.json";

/// What a fixture folder holds: every lane with its file, its size and its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The fixture format, [`FORMAT`].
    pub format: u32,
    /// The Kotlin test that wrote the folder.
    pub generator: String,
    /// The commit the Kotlin tree stood at when an answer last moved. For the reader; nothing is decided by it.
    pub commit: String,
    /// Every lane, by name.
    pub lanes: BTreeMap<String, LaneEntry>,
}

impl Manifest {
    /// The cases of every lane together.
    pub fn total_cases(&self) -> usize {
        self.lanes.values().map(|l| l.cases).sum()
    }
}

/// One lane as the manifest names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaneEntry {
    /// The lane's file, a plain name inside the folder.
    pub file: String,
    /// The Kotlin declaration the lane records.
    pub kotlin: String,
    /// How many cases the file holds.
    pub cases: usize,
    /// The file's SHA-256, lowercase hex.
    pub sha256: String,
}

/// A lane's file: the cases Kotlin answered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    /// The lane's name, the same as in the manifest.
    pub lane: String,
    /// The Kotlin declaration the lane records.
    pub kotlin: String,
    /// The cases, in the order the exporter wrote them.
    pub cases: Vec<Case>,
}

/// One question and Kotlin's answer to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// The case's name, unique in its lane.
    pub name: String,
    /// What went in.
    pub input: Value,
    /// What Kotlin answered.
    pub expect: Value,
    /// Words for the person reading the file, such as a double as a decimal beside its bits. Never compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Why a fixture folder was refused.
#[derive(Debug)]
pub enum FixtureError {
    /// A file could not be read.
    Io {
        /// The file.
        path: PathBuf,
        /// The system's words.
        error: String,
    },
    /// A file is not the JSON this crate reads.
    Json {
        /// The file.
        path: PathBuf,
        /// The parser's words.
        error: String,
    },
    /// The manifest is of another format.
    Format {
        /// The format found.
        found: u32,
    },
    /// The manifest names no lanes.
    NoLanes,
    /// A lane's file name is not a plain name.
    UnsafeName {
        /// The name.
        file: String,
    },
    /// A file's bytes are not the ones the manifest was written for.
    Hash {
        /// The lane it is.
        lane: String,
        /// The file.
        file: String,
        /// The manifest's hash.
        manifest: String,
        /// The file's hash.
        found: String,
    },
    /// The folder holds something the manifest does not name.
    Stray {
        /// The entry's name.
        file: String,
    },
    /// The manifest has no lane of this name.
    UnknownLane {
        /// The name asked for.
        lane: String,
    },
    /// A lane's file says it is another lane, or names another Kotlin declaration.
    LaneHeader {
        /// The lane.
        lane: String,
        /// What disagrees.
        what: String,
    },
    /// A lane's file holds a different number of cases from the manifest.
    CaseCount {
        /// The lane.
        lane: String,
        /// The manifest's count.
        manifest: usize,
        /// The file's count.
        found: usize,
    },
    /// A lane holds no cases: it would compare nothing.
    Empty {
        /// The lane.
        lane: String,
    },
    /// Two cases of a lane share a name.
    DuplicateCase {
        /// The lane.
        lane: String,
        /// The name.
        name: String,
    },
    /// A fixture holds text that looks like somebody's own folder or address. Fixtures are synthetic.
    Private {
        /// The file.
        file: String,
        /// What was found.
        what: String,
    },
}

impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => write!(f, "cannot read {}: {error}", path.display()),
            Self::Json { path, error } => write!(f, "{} is not a fixture: {error}", path.display()),
            Self::Format { found } => write!(f, "the manifest is format {found}, and this reads format {FORMAT}"),
            Self::NoLanes => write!(f, "the manifest names no lanes"),
            Self::UnsafeName { file } => write!(f, "the lane file name {file:?} is not a plain name"),
            Self::Hash { lane, file, manifest, found } => {
                write!(
                    f,
                    "{file} is not the file the manifest was written for (manifest {manifest}, file {found}). If the change \
                     in it is meant, `cargo xtask parity --write --lane {lane}` writes its answers and the manifest; while \
                     the Kotlin app is here, Kotlin does: `cd app && NEUE_PARITY_WRITE=1 ./gradlew :core:jvmTest --tests \
                     '*ParityFixturesTest'`"
                )
            }
            Self::Stray { file } => write!(f, "{file} is in the folder and not in the manifest"),
            Self::UnknownLane { lane } => write!(f, "the manifest has no lane {lane:?}"),
            Self::LaneHeader { lane, what } => write!(f, "lane {lane}: {what}"),
            Self::CaseCount { lane, manifest, found } => {
                write!(f, "lane {lane}: the manifest counts {manifest} cases and the file holds {found}")
            }
            Self::Empty { lane } => write!(f, "lane {lane} holds no cases, so it would compare nothing"),
            Self::DuplicateCase { lane, name } => write!(f, "lane {lane}: two cases are named {name:?}"),
            Self::Private { file, what } => write!(f, "{file} holds {what}: fixtures are synthetic"),
        }
    }
}

impl std::error::Error for FixtureError {}

/// The fixtures committed in this repository, `fixtures/parity` at its root.
pub fn committed_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/parity")
}

/// The folder the tests read: the one [`DIR_ENV`] names, else the committed one.
pub fn dir() -> PathBuf {
    match std::env::var_os(DIR_ENV) {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => committed_dir(),
    }
}

/// A byte string's SHA-256 as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let sum = to_hex(&Sha256::digest(bytes));
    words::summed(&sum, bytes);
    sum
}

/// Bytes as the fixtures hold them: lowercase hex, two digits a byte.
pub fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from_digit(u32::from(byte >> 4), 16).expect("a nibble"));
        out.push(char::from_digit(u32::from(byte & 0xf), 16).expect("a nibble"));
    }
    out
}

/// The bytes of [`to_hex`]'s text, or `None` when it is not hex of a whole number of bytes.
pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> =
        text.chars().map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok())).collect::<Option<_>>()?;
    digits.len().is_multiple_of(2).then(|| digits.chunks_exact(2).map(|pair| pair[0] << 4 | pair[1]).collect())
}

/// A double as the fixtures hold one, `{"bits": "<16 hex digits>"}`: its bits, never a decimal, which one language
/// would print and the other parse.
///
/// Every NaN is written as the one canonical NaN, as the exporter's `Double.toBits` writes it: which NaN an
/// operation makes is the processor's choice, not the code's, and differs between x86 and ARM.
pub fn double_bits(value: f64) -> Value {
    let bits = if value.is_nan() { 0x7ff8_0000_0000_0000 } else { value.to_bits() };
    serde_json::json!({ "bits": format!("{bits:016x}") })
}

/// A tolerance a runner declares for one field (`docs/rust/R4.md`, "What 'the same' means in R4"): a double that
/// passed through `exp`, `ln`, `pow` or the like, which the JVM's `Math` and each platform's maths library may round
/// differently in the last place, so that no port can match Kotlin bit for bit on every system.
///
/// Kotlin writes such a double as `{"near": "<16 hex digits>"}`, where it writes `{"bits": …}` for one held exactly,
/// and the runner answers it with [`near`], which carries the tolerance the runner declares beside its own bits.
/// [`diff`] compares the two by value only when both sides have exactly those shapes; anything else is compared as
/// ever, bit for bit and key for key. Whatever is decided from such a value (an order, a count, a call) is not
/// written `near` and stays exact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Within {
    /// The largest difference allowed, as a share of the larger of the two values.
    pub relative: f64,
    /// The largest difference allowed whatever the values' size, for values near zero.
    pub absolute: f64,
}

impl Within {
    /// Whether Kotlin's `kotlin` and the port's `rust` are the same within this tolerance: a NaN only to a NaN, an
    /// infinity only to itself, and two finite values when they differ by no more than [`Within::absolute`] or no more
    /// than [`Within::relative`] of the larger. A tolerance that is negative, not finite or wider than
    /// [`Within::CEILING`] holds nothing.
    pub fn holds(&self, kotlin: f64, rust: f64) -> bool {
        if !self.sound() {
            return false;
        }
        if kotlin.is_nan() || rust.is_nan() {
            return kotlin.is_nan() && rust.is_nan();
        }
        if kotlin.is_infinite() || rust.is_infinite() {
            return kotlin.to_bits() == rust.to_bits();
        }
        let gap = (kotlin - rust).abs();
        gap <= self.absolute || gap <= self.relative * kotlin.abs().max(rust.abs())
    }

    /// The widest tolerance any runner may declare: R4's starting one (relative 1e-9, absolute 1e-12). It is a ceiling
    /// in code, so that a tolerance is never widened to make a case pass without this line changing in review.
    pub const CEILING: Within = Within { relative: 1e-9, absolute: 1e-12 };

    fn sound(&self) -> bool {
        self.relative.is_finite()
            && self.absolute.is_finite()
            && (0.0..=Self::CEILING.relative).contains(&self.relative)
            && (0.0..=Self::CEILING.absolute).contains(&self.absolute)
    }
}

/// A double the runner answers within a tolerance it declares ([`Within`]):
/// `{"near": "<16 hex digits>", "relative": …, "absolute": …}`. NaN is written as the one canonical NaN, as
/// [`double_bits`] writes it.
pub fn near(value: f64, within: Within) -> Value {
    let bits = if value.is_nan() { 0x7ff8_0000_0000_0000 } else { value.to_bits() };
    serde_json::json!({ "near": format!("{bits:016x}"), "relative": within.relative, "absolute": within.absolute })
}

/// The double of 16 lowercase hex digits.
fn hex_double(text: &str) -> Option<f64> {
    if text.len() != 16 || !text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    u64::from_str_radix(text, 16).ok().map(f64::from_bits)
}

/// Kotlin's side of a field held within a tolerance: an object with the one key `near` and a double's 16 hex digits.
pub fn near_of(value: &Value) -> Option<f64> {
    match value {
        Value::Object(map) if map.len() == 1 => map.get("near")?.as_str().and_then(hex_double),
        _ => None,
    }
}

/// The port's side of a field held within a tolerance ([`near`]): its double and the tolerance it declares.
fn near_answer(value: &Value) -> Option<(f64, Within)> {
    let Value::Object(map) = value else { return None };
    if map.len() != 3 {
        return None;
    }
    let rust = map.get("near")?.as_str().and_then(hex_double)?;
    let relative = map.get("relative")?.as_f64()?;
    let absolute = map.get("absolute")?.as_f64()?;
    let within = Within { relative, absolute };
    within.sound().then_some((rust, within))
}

/// One field compared within a tolerance, with Kotlin's double, the port's and the tolerance: what [`drift`] lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Drift {
    /// Where, as [`diff`] writes paths.
    pub path: String,
    /// What Kotlin answered.
    pub kotlin: f64,
    /// What the port answered.
    pub rust: f64,
    /// The tolerance the runner declared.
    pub within: Within,
}

/// Every field of `expected` held within a tolerance that `actual` answers in its own shape, with both values: how
/// far the port drifts from Kotlin where it is allowed to. Places where the two differ in shape are left out; [`diff`]
/// reports those.
pub fn drift(expected: &Value, actual: &Value) -> Vec<Drift> {
    fn gather(path: &str, expected: &Value, actual: &Value, out: &mut Vec<Drift>) {
        if let (Some(kotlin), Some((rust, within))) = (near_of(expected), near_answer(actual)) {
            out.push(Drift { path: path.to_string(), kotlin, rust, within });
            return;
        }
        match (expected, actual) {
            (Value::Array(a), Value::Array(b)) => {
                for (i, (x, y)) in a.iter().zip(b).enumerate() {
                    gather(&format!("{path}[{i}]"), x, y, out);
                }
            }
            (Value::Object(a), Value::Object(b)) => {
                for (key, x) in a {
                    if let Some(y) = b.get(key) {
                        gather(&format!("{path}.{key}"), x, y, out);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    gather("$", expected, actual, &mut out);
    out
}

fn read(path: &Path) -> Result<Vec<u8>, FixtureError> {
    fs::read(path).map_err(|e| FixtureError::Io { path: path.to_path_buf(), error: e.to_string() })
}

fn plain_name(file: &str) -> bool {
    !file.is_empty()
        && file != MANIFEST
        && Path::new(file).extension().is_some_and(|e| e == "json")
        && file.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
        && !file.starts_with('.')
}

/// A JSON text read only to be sure that no object in it gives a key twice, however deep.
///
/// `serde_json` keeps the second of two equal keys and says nothing, and another reader may keep the first: a file
/// that could mean two things is refused before either is read.
struct UniqueKeys;

impl<'de> Deserialize<'de> for UniqueKeys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueKeys)
    }
}

impl<'de> Visitor<'de> for UniqueKeys {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self, A::Error> {
        while items.next_element::<Self>()?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Self, A::Error> {
        let mut keys = BTreeSet::new();
        while let Some(key) = entries.next_key::<String>()? {
            entries.next_value::<Self>()?;
            if keys.contains(&key) {
                return Err(de::Error::custom(format!("one object gives the key {key:?} twice")));
            }
            keys.insert(key);
        }
        Ok(self)
    }
}

/// A fixture file's JSON as `T`, once no object in it gives a key twice ([`UniqueKeys`]).
fn parse<T: DeserializeOwned>(path: &Path, bytes: &[u8]) -> Result<T, FixtureError> {
    let not_a_fixture = |e: serde_json::Error| FixtureError::Json { path: path.to_path_buf(), error: e.to_string() };
    serde_json::from_slice::<UniqueKeys>(bytes).map_err(not_a_fixture)?;
    serde_json::from_slice(bytes).map_err(not_a_fixture)
}

/// Reads a folder's manifest and checks its format and its lanes' file names. No lane file is opened.
pub fn read_manifest(dir: &Path) -> Result<Manifest, FixtureError> {
    let path = dir.join(MANIFEST);
    let bytes = read(&path)?;
    let manifest: Manifest = parse(&path, &bytes)?;
    if manifest.format != FORMAT {
        return Err(FixtureError::Format { found: manifest.format });
    }
    if manifest.lanes.is_empty() {
        return Err(FixtureError::NoLanes);
    }
    for (name, entry) in &manifest.lanes {
        if !plain_name(&entry.file) || entry.file != format!("{name}.json") {
            return Err(FixtureError::UnsafeName { file: entry.file.clone() });
        }
    }
    Ok(manifest)
}

/// Reads one lane, having checked its bytes against the manifest's hash and its header and count against the
/// manifest's entry.
pub fn load_lane(dir: &Path, manifest: &Manifest, name: &str) -> Result<Lane, FixtureError> {
    let entry = manifest.lanes.get(name).ok_or_else(|| FixtureError::UnknownLane { lane: name.to_string() })?;
    let path = dir.join(&entry.file);
    let bytes = read(&path)?;
    let found = sha256_hex(&bytes);
    if found != entry.sha256 {
        return Err(FixtureError::Hash {
            lane: name.to_string(),
            file: entry.file.clone(),
            manifest: entry.sha256.clone(),
            found,
        });
    }
    let lane: Lane = parse(&path, &bytes)?;
    if lane.lane != name {
        return Err(FixtureError::LaneHeader {
            lane: name.to_string(),
            what: format!("its file says {:?}", lane.lane),
        });
    }
    if lane.kotlin != entry.kotlin {
        return Err(FixtureError::LaneHeader {
            lane: name.to_string(),
            what: format!("its file records {:?} and the manifest {:?}", lane.kotlin, entry.kotlin),
        });
    }
    if lane.cases.is_empty() {
        return Err(FixtureError::Empty { lane: name.to_string() });
    }
    if lane.cases.len() != entry.cases {
        return Err(FixtureError::CaseCount { lane: name.to_string(), manifest: entry.cases, found: lane.cases.len() });
    }
    let mut names = BTreeSet::new();
    for case in &lane.cases {
        if !names.insert(case.name.as_str()) {
            return Err(FixtureError::DuplicateCase { lane: name.to_string(), name: case.name.clone() });
        }
    }
    Ok(lane)
}

/// Checks a whole folder: the manifest, every lane ([`load_lane`]), nothing in the folder the manifest does not name,
/// and no text that looks like a person's own folder or address ([`private_looking`]).
pub fn verify(dir: &Path) -> Result<Manifest, FixtureError> {
    let manifest = read_manifest(dir)?;
    let named: BTreeSet<&str> = manifest.lanes.values().map(|l| l.file.as_str()).collect();
    let entries = fs::read_dir(dir).map_err(|e| FixtureError::Io { path: dir.to_path_buf(), error: e.to_string() })?;
    for entry in entries {
        let entry = entry.map_err(|e| FixtureError::Io { path: dir.to_path_buf(), error: e.to_string() })?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if file != MANIFEST && !named.contains(file.as_str()) {
            return Err(FixtureError::Stray { file });
        }
    }
    for (name, entry) in &manifest.lanes {
        let lane = load_lane(dir, &manifest, name)?;
        for case in &lane.cases {
            let words = Value::Array(vec![case.name.clone().into(), case.note.clone().into()]);
            for value in [&words, &case.input, &case.expect] {
                if let Some(what) = private_looking(value) {
                    return Err(FixtureError::Private { file: entry.file.clone(), what });
                }
            }
        }
    }
    Ok(manifest)
}

/// Text in `value` that looks like it came from a real machine or person: a home folder, the Kotlin app's data
/// folder, an e-mail address. Fixtures are built from synthetic values in the exporter's source, so any of these is
/// a mistake to stop before it is committed to a public repository.
pub fn private_looking(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => private_text(text),
        Value::Array(items) => items.iter().find_map(private_looking),
        Value::Object(map) => map.iter().find_map(|(key, item)| private_text(key).or_else(|| private_looking(item))),
        _ => None,
    }
}

fn private_text(text: &str) -> Option<String> {
    const MARKS: [&str; 9] = [
        "/users/",
        "/home/",
        "\\users\\",
        "appdata",
        "application support",
        ".local/share",
        "neuemastertool",
        "neue-master-tool",
        "kai_master_tool",
    ];
    let folded = text.to_lowercase();
    if let Some(mark) = MARKS.iter().find(|mark| folded.contains(**mark)) {
        return Some(format!("{mark:?}, which reads as a real folder"));
    }
    looks_like_address(text).then(|| "what reads as an e-mail address".to_string())
}

/// `local@domain.tld`: a letter or digit before the `@`, and after it a dot followed by two letters or more.
fn looks_like_address(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().any(|(at, c)| {
        if *c != '@' || at == 0 || !chars[at - 1].is_alphanumeric() {
            return false;
        }
        let host: Vec<char> =
            chars[at + 1..].iter().copied().take_while(|c| c.is_alphanumeric() || *c == '.' || *c == '-').collect();
        let Some(dot) = host.iter().rposition(|c| *c == '.') else { return false };
        dot > 0 && host.len() - dot > 2 && host[dot + 1..].iter().all(|c| c.is_alphabetic())
    })
}

/// One place two values differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// Where, as a path from the value's root: `$.numbers[2]`.
    pub path: String,
    /// What Kotlin answered there.
    pub expected: String,
    /// What Rust answered there.
    pub actual: String,
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: Kotlin {} / Rust {}", self.path, self.expected, self.actual)
    }
}

/// Where `actual` differs from `expected`, as parsed values.
///
/// - Objects are equal when they hold the same keys with equal values; the order of keys does not count.
/// - Arrays are equal when they are the same length with equal items in order.
/// - A whole number is equal to the same whole number. A decimal is equal to a decimal of the same bits. A whole
///   number is never equal to a decimal (`1` and `1.0` differ): Kotlin writes an `Int` and a `Double` differently,
///   so the difference is a type error in a port. Lanes that hold doubles record their bits as text.
/// - Strings are equal code point for code point.
/// - A field Kotlin wrote `near` is equal to the port's [`near`] answer within the tolerance that answer declares
///   ([`Within`]), and to nothing else of another shape.
pub fn diff(expected: &Value, actual: &Value) -> Vec<Difference> {
    let mut out = Vec::new();
    walk("$", expected, actual, &mut out);
    out
}

fn brief(value: &Value) -> String {
    let text = value.to_string();
    if text.chars().count() > 160 { text.chars().take(160).collect::<String>() + "…" } else { text }
}

fn walk(path: &str, expected: &Value, actual: &Value, out: &mut Vec<Difference>) {
    let differ = |out: &mut Vec<Difference>| {
        out.push(Difference { path: path.to_string(), expected: brief(expected), actual: brief(actual) });
    };
    if let (Some(kotlin), Some((rust, within))) = (near_of(expected), near_answer(actual)) {
        if !within.holds(kotlin, rust) {
            differ(out);
        }
        return;
    }
    match (expected, actual) {
        (Value::Null, Value::Null) => {}
        (Value::Bool(a), Value::Bool(b)) if a == b => {}
        (Value::String(a), Value::String(b)) if a == b => {}
        (Value::Number(a), Value::Number(b)) => {
            let same = match (a.as_i64(), b.as_i64(), a.as_u64(), b.as_u64()) {
                (Some(x), Some(y), _, _) => x == y,
                (_, _, Some(x), Some(y)) => x == y,
                (None, None, None, None) => match (a.as_f64(), b.as_f64()) {
                    (Some(x), Some(y)) => x.to_bits() == y.to_bits(),
                    _ => false,
                },
                _ => false,
            };
            if !same {
                differ(out);
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(Difference {
                    path: path.to_string(),
                    expected: format!("{} items", a.len()),
                    actual: format!("{} items", b.len()),
                });
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                walk(&format!("{path}[{i}]"), x, y, out);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for key in keys {
                let at = format!("{path}.{key}");
                match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) => walk(&at, x, y, out),
                    (Some(x), None) => out.push(Difference { path: at, expected: brief(x), actual: "(no key)".into() }),
                    (None, Some(y)) => out.push(Difference { path: at, expected: "(no key)".into(), actual: brief(y) }),
                    (None, None) => {}
                }
            }
        }
        _ => differ(out),
    }
}

/// A case Rust answered differently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// The case's name.
    pub case: String,
    /// Where the answers differ, or the panic's words when the port panicked on the input.
    pub differences: Vec<Difference>,
}

/// What running a lane found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneOutcome {
    /// The lane.
    pub lane: String,
    /// How many cases were compared. Never zero: an empty lane is refused before it runs.
    pub compared: usize,
    /// The cases Rust answered differently.
    pub mismatches: Vec<Mismatch>,
}

impl LaneOutcome {
    /// Whether every case agreed.
    pub fn agrees(&self) -> bool {
        self.mismatches.is_empty()
    }

    /// The mismatches in words, a line each, for a test's failure message.
    pub fn report(&self) -> String {
        let mut text = format!("lane {}: {} of {} cases differ", self.lane, self.mismatches.len(), self.compared);
        for mismatch in &self.mismatches {
            for difference in &mismatch.differences {
                text.push_str(&format!("\n  {} · {difference}", mismatch.case));
            }
        }
        text
    }
}

/// Where `actual`'s answer to one case differs from Kotlin's. A panic inside `actual` is a difference, with the
/// panic's words.
fn asked(case: &Case, actual: &dyn Fn(&Value) -> Value) -> Vec<Difference> {
    match panic::catch_unwind(AssertUnwindSafe(|| actual(&case.input))) {
        Ok(value) => diff(&case.expect, &value),
        Err(payload) => {
            let words = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_string()))
                .unwrap_or_else(|| "a panic with no words".to_string());
            vec![Difference { path: "$".into(), expected: brief(&case.expect), actual: format!("panicked: {words}") }]
        }
    }
}

/// Runs every case of a lane through `actual`, the Rust implementation, and compares its answers with Kotlin's.
///
/// Every case is run even after one differs, so a failure names all of them. A panic inside `actual` is a mismatch
/// for that case, with the panic's words, and the other cases still run.
///
/// The cases that agreed are then asked once more, last case first. A port that keeps something from one call to
/// the next can be right in the file's order and in no other, and this is the one other order tried: it finds what
/// depends on the order, and it is no proof that a port keeps nothing.
pub fn run_lane(
    dir: &Path,
    manifest: &Manifest,
    name: &str,
    actual: &dyn Fn(&Value) -> Value,
) -> Result<LaneOutcome, FixtureError> {
    let lane = load_lane(dir, manifest, name)?;
    let mut mismatches = Vec::new();
    let mut agreed = Vec::new();
    for case in &lane.cases {
        let differences = asked(case, actual);
        if differences.is_empty() {
            agreed.push(case);
        } else {
            mismatches.push(Mismatch { case: case.name.clone(), differences });
        }
    }
    for case in agreed.into_iter().rev() {
        let differences = asked(case, actual);
        if !differences.is_empty() {
            mismatches.push(Mismatch { case: format!("{} (asked again, last case first)", case.name), differences });
        }
    }
    Ok(LaneOutcome { lane: name.to_string(), compared: lane.cases.len(), mismatches })
}

/// What differs between a fresh export and the committed folder, in words. Empty when the committed fixtures are
/// what Kotlin answers now.
///
/// Lane files are compared byte for byte. The manifests are compared without `commit`, which differs by design.
pub fn compare_dirs(fresh: &Path, committed: &Path) -> Result<Vec<String>, FixtureError> {
    let fresh_manifest = verify(fresh)?;
    let committed_manifest = verify(committed)?;
    let mut out = Vec::new();
    let names: BTreeSet<&String> = fresh_manifest.lanes.keys().chain(committed_manifest.lanes.keys()).collect();
    for name in names {
        match (fresh_manifest.lanes.get(name), committed_manifest.lanes.get(name)) {
            (Some(_), None) => out.push(format!("lane {name}: Kotlin exports it and it is not committed")),
            (None, Some(_)) => out.push(format!("lane {name}: committed, and Kotlin no longer exports it")),
            (Some(a), Some(b)) => {
                if a != b {
                    out.push(format!(
                        "lane {name}: Kotlin now answers {} cases (sha256 {}), committed {} cases (sha256 {})",
                        a.cases, a.sha256, b.cases, b.sha256
                    ));
                } else if read(&fresh.join(&a.file))? != read(&committed.join(&b.file))? {
                    out.push(format!("lane {name}: the files differ"));
                }
            }
            (None, None) => {}
        }
    }
    if fresh_manifest.format != committed_manifest.format || fresh_manifest.generator != committed_manifest.generator {
        out.push("the manifests name another format or generator".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn equal_values_do_not_differ_whatever_their_key_order() {
        let a: Value = serde_json::from_str(r#"{"a":1,"b":[true,null,"x"],"c":{"d":2}}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{ "c": {"d": 2}, "b": [true, null, "x"], "a": 1 }"#).unwrap();
        assert!(diff(&a, &b).is_empty());
    }

    #[test]
    fn every_kind_of_difference_is_found_and_placed() {
        let expected = json!({"n": 1, "s": "a", "list": [1, 2, 3], "gone": true, "deep": {"x": null}});
        let actual = json!({"n": 2, "s": "b", "list": [1, 9], "new": true, "deep": {"x": 0}});
        let paths: Vec<String> = diff(&expected, &actual).into_iter().map(|d| d.path).collect();
        assert_eq!(paths, ["$.deep.x", "$.gone", "$.list", "$.list[1]", "$.n", "$.new", "$.s"]);
    }

    #[test]
    fn a_whole_number_is_not_a_decimal() {
        let one: Value = serde_json::from_str("1").unwrap();
        let one_point: Value = serde_json::from_str("1.0").unwrap();
        assert_eq!(diff(&one, &one_point).len(), 1);
        assert!(diff(&one_point, &serde_json::from_str("1.0").unwrap()).is_empty());
    }

    #[test]
    fn decimals_are_equal_only_bit_for_bit() {
        let a: Value = serde_json::from_str("0.1").unwrap();
        let b: Value = serde_json::from_str("0.10000000000000002").unwrap();
        assert_eq!(diff(&a, &b).len(), 1);
        let zero: Value = serde_json::from_str("0.0").unwrap();
        let minus_zero: Value = serde_json::from_str("-0.0").unwrap();
        assert_eq!(diff(&zero, &minus_zero).len(), 1);
    }

    #[test]
    fn large_whole_numbers_keep_every_digit() {
        let a: Value = serde_json::from_str("18446744073709551615").unwrap();
        let b: Value = serde_json::from_str("18446744073709551614").unwrap();
        assert_eq!(diff(&a, &b).len(), 1);
        assert!(diff(&a, &a.clone()).is_empty());
        let low: Value = serde_json::from_str("-9223372036854775808").unwrap();
        assert_eq!(diff(&low, &a).len(), 1);
    }

    #[test]
    fn hex_and_double_bits() {
        assert_eq!(to_hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
        assert_eq!(from_hex("000fa0ff"), Some(vec![0x00, 0x0f, 0xa0, 0xff]));
        assert_eq!(from_hex(""), Some(Vec::new()));
        assert_eq!(from_hex("0"), None);
        assert_eq!(from_hex("0g"), None);
        assert_eq!(double_bits(1.0), json!({"bits": "3ff0000000000000"}));
        assert_eq!(double_bits(-0.0), json!({"bits": "8000000000000000"}));
        assert_eq!(double_bits(f64::INFINITY), json!({"bits": "7ff0000000000000"}));
        let other_nan = f64::from_bits(0xfff8_0000_0000_0001);
        assert!(other_nan.is_nan());
        assert_eq!(double_bits(other_nan), double_bits(f64::NAN), "every NaN is the one NaN");
        assert_eq!(double_bits(f64::NAN), json!({"bits": "7ff8000000000000"}));
    }

    #[test]
    fn a_near_field_is_held_within_the_tolerance_its_runner_declares() {
        let within = Within { relative: 1e-9, absolute: 1e-12 };
        let kotlin = |x: f64| json!({ "near": format!("{:016x}", x.to_bits()) });
        let same = |a: f64, b: f64| diff(&kotlin(a), &near(b, within)).is_empty();
        assert!(same(1.0, 1.0));
        assert!(same(1.0, 1.0 + 1e-10), "a tenth of the relative tolerance");
        assert!(!same(1.0, 1.0 + 1e-8), "ten times the relative tolerance");
        assert!(same(1e6, 1e6 + 1e-4), "relative to the larger value");
        assert!(!same(1e6, 1e6 + 1e-2));
        assert!(same(0.0, 5e-13), "the absolute floor near zero");
        assert!(!same(0.0, 5e-12));
        assert!(same(0.0, -0.0), "the two zeroes are within any tolerance");
        assert!(same(f64::NAN, f64::from_bits(0xfff8_0000_0000_0001)), "a NaN is a NaN");
        assert!(!same(f64::NAN, 0.0) && !same(0.0, f64::NAN));
        assert!(same(f64::INFINITY, f64::INFINITY));
        assert!(
            !same(f64::INFINITY, f64::NEG_INFINITY) && !same(f64::INFINITY, f64::MAX) && !same(f64::MAX, -f64::MAX)
        );
        // Only the two shapes meet by value: Kotlin's exact bits, a runner's answer without its tolerance, a tolerance
        // that is not one and a key more are compared as ever.
        assert!(!diff(&double_bits(1.0), &near(1.0, within)).is_empty());
        assert!(!diff(&kotlin(1.0), &double_bits(1.0)).is_empty());
        assert!(diff(&kotlin(1.0), &json!({ "near": "3ff0000000000000" })).is_empty(), "bit for bit without one");
        assert!(!diff(&kotlin(1.0), &json!({ "near": "3ff0000000000001" })).is_empty());
        for broken in [-1e-9, f64::NAN, f64::INFINITY] {
            let answer = near(1.0, Within { relative: broken, absolute: 1e-12 });
            assert!(!diff(&kotlin(1.0), &answer).is_empty(), "{broken}");
        }
        let mut more = near(1.0, within);
        more["also"] = json!(1);
        assert!(!diff(&kotlin(1.0), &more).is_empty());
        assert!(!diff(&json!({ "near": "3FF0000000000000" }), &near(1.0, within)).is_empty(), "lowercase hex only");
        // Inside a list and an object, and where it differs, at its own path.
        let expected = json!({ "theta": [kotlin(1.0), kotlin(2.0)], "n": 3 });
        let actual = json!({ "theta": [near(1.0 + 1e-12, within), near(2.1, within)], "n": 3 });
        let paths: Vec<String> = diff(&expected, &actual).into_iter().map(|d| d.path).collect();
        assert_eq!(paths, ["$.theta[1]"]);
        let drifts = drift(&expected, &actual);
        assert_eq!(drifts.len(), 2);
        assert_eq!(drifts[0].path, "$.theta[0]");
        assert_eq!((drifts[1].kotlin, drifts[1].rust, drifts[1].within), (2.0, 2.1, within));
    }

    #[test]
    fn the_hash_is_sha_256() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn real_folders_and_addresses_are_recognised_and_synthetic_text_is_not() {
        for private in [
            "C:\\Users\\someone\\decks",
            "/home/someone/.local/share/x",
            "/Users/someone/Library/Application Support/NeueMasterTool",
            "someone@example.com",
            "write to a.b-c@mail.example.org today",
        ] {
            assert!(private_looking(&json!({"k": [private]})).is_some(), "{private}");
        }
        for synthetic in ["v1.2.3", "a@b", "@", "1.2@", "x @ y.zz", "user@host", "NMT1:ABC", "é@", "name@.com"] {
            assert!(private_looking(&json!([synthetic])).is_none(), "{synthetic}");
        }
        assert!(private_looking(&json!({"/home/x": 1})).is_some(), "keys are read too");
    }

    #[test]
    fn only_plain_json_names_are_lane_files() {
        for good in ["base45.json", "app-version.json", "kotlin-chars.json"] {
            assert!(plain_name(good), "{good}");
        }
        for bad in
            ["", "manifest.json", "../x.json", "a/b.json", "a\\b.json", ".hidden.json", "x.txt", "X.json", "a b.json"]
        {
            assert!(!plain_name(bad), "{bad}");
        }
    }
}
