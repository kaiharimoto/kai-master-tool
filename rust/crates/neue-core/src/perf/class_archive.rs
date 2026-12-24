//! `core/perf/ClassArchive.kt`: the care of the Java runtime's class archive beside the Windows app: what the runtime made of it
//! at start, and what is deleted or turned off for it. The Rust app has none; this is held for the reference, and the names
//! tell an update what the Kotlin app left behind.
//!
//! Parity lane: `operator-updates`.

use crate::kotlin;
use crate::kotlinx_class;

/// `PREFIX`.
pub const PREFIX: &str = "neue-";
/// `SUFFIX`.
pub const SUFFIX: &str = ".jsa";
/// `OFF_FILE`: a file in the data folder that turns the archive off.
pub const OFF_FILE: &str = "class-archive-off";
/// `OFF_PROPERTY`.
pub const OFF_PROPERTY: &str = "neue.classArchive";
/// `KEEP`: how many archives [`Tried`] remembers.
pub const KEEP: usize = 8;

/// `fileName(version)`.
#[must_use]
pub fn file_name(version: &str) -> String {
    format!("{PREFIX}{version}{SUFFIX}")
}

/// `Seen`: what the runtime said at start.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Seen {
    /// The archive the launcher named.
    pub configured: Option<String>,
    /// Some archive is mapped.
    pub sharing: bool,
    /// Whether the runtime still means to write one.
    pub auto_create: Option<bool>,
    /// The path it writes to as this run ends.
    pub writes_at_exit: Option<String>,
    /// A file stands at the path.
    pub file: bool,
    /// A folder does: the way off.
    pub folder: bool,
}

/// `State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// None is configured.
    None,
    /// Mapped from it.
    Loaded,
    /// Absent, and written as this run ends.
    Writing,
    /// There, and not used.
    Unused,
    /// Absent, and none under it.
    NoBase,
    /// The way off stands there.
    Off,
}

impl State {
    /// Every one, in order.
    pub const ENTRIES: [Self; 6] = [Self::None, Self::Loaded, Self::Writing, Self::Unused, Self::NoBase, Self::Off];
}

/// `state(s)`.
#[must_use]
pub fn state(s: &Seen) -> State {
    let some = |t: &Option<String>| t.as_ref().is_some_and(|t| !t.is_empty());
    let writes = some(&s.writes_at_exit);
    if !some(&s.configured) {
        State::None
    } else if s.folder {
        State::Off
    } else if writes && s.sharing {
        State::Writing
    } else if s.file && s.sharing && s.auto_create == Some(false) && !writes {
        State::Loaded
    } else if s.file {
        State::Unused
    } else {
        State::NoBase
    }
}

/// `Step`: what a start does to the archive's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A file is deleted.
    Delete(String),
    /// The way off is put there.
    TurnOff(String),
    /// The way off is taken away.
    TurnOn(String),
    /// Whether the folder can be written is looked at.
    CheckWritable,
}

/// `steps(names, mine, state, off)`: the steps of this start, other versions' archives going every time.
#[must_use]
pub fn steps(names: &[String], mine: &str, state: State, off: bool) -> Vec<Step> {
    if state == State::None {
        return Vec::new();
    }
    let mut others: Vec<&String> = names.iter().filter(|n| *n != mine && ours(n)).collect();
    others.sort_by(|a, b| kotlin::compare(a, b));
    let mut out: Vec<Step> = others.into_iter().cloned().map(Step::Delete).collect();
    out.extend(match (off, state) {
        (true, State::Off) => None,
        (true, _) => Some(Step::TurnOff(mine.to_string())),
        (false, State::Off) => Some(Step::TurnOn(mine.to_string())),
        (false, State::Unused) => Some(Step::Delete(mine.to_string())),
        (false, State::Writing) => Some(Step::CheckWritable),
        (false, _) => None,
    });
    out
}

/// `ours(name)`: a name its care may delete.
#[must_use]
pub fn ours(name: &str) -> bool {
    let kept = |what: &str| name.contains(&format!("{SUFFIX}.{what}-"));
    name.starts_with(PREFIX) && (name.ends_with(SUFFIX) || kept("aside") || kept("probe"))
}

/// `asideName(name, pid)`.
#[must_use]
pub fn aside_name(name: &str, pid: i64) -> String {
    format!("{name}.aside-{pid}")
}

/// `line(state, file, bytes, off, did, writable)`: the launch line's words.
#[must_use]
pub fn line(
    state: State,
    file: &str,
    bytes: Option<i64>,
    off: Option<&str>,
    did: &[String],
    writable: Option<bool>,
) -> String {
    const MB: i64 = 1024 * 1024;
    let size = bytes.filter(|b| *b > 0).map(|b| format!(" {} MB", b.wrapping_add(MB / 2) / MB)).unwrap_or_default();
    let head = match (state, off) {
        (State::None, _) => "none configured".to_string(),
        (State::Loaded, _) => format!("loaded ({file}{size})"),
        (State::Writing, _) if writable == Some(false) => format!(
            "absent, and its folder cannot be written: the runtime tries as each run ends and gives up (code 1); turn it off with <data>/{OFF_FILE}"
        ),
        (State::Writing, _) => format!("absent, written as this run ends ({file})"),
        (State::Unused, _) => {
            format!("not loaded, deleted ({file}: the runtime could not use it; the next run writes it again)")
        }
        (State::NoBase, _) => "absent, and the runtime has no base archive, so none is used or written".to_string(),
        (State::Off, Some(off)) => format!("off ({off}), none used"),
        (State::Off, None) => "back on: written as the next run ends".to_string(),
    };
    let turned = match off {
        None => String::new(),
        Some(_) if state == State::Off => String::new(),
        // The runtime decided at start to write it as this run ends; the folder now there makes that fail.
        Some(off) if state == State::Writing => format!(
            " \u{b7} off ({off}): none is used from the next start; this run's own write fails as it ends (code 1), once"
        ),
        Some(off) => format!(" \u{b7} off ({off}): none is used from the next start"),
    };
    let tidy = if did.is_empty() { String::new() } else { format!(" \u{b7} {}", did.join(", ")) };
    format!("class archive: {head}{turned}{tidy}")
}

kotlinx_class! {
    /// `Tried`: the archives whose folder was found not to be written to, so that each is looked at once.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Tried {
        /// Their names.
        "unwritable" => pub unwritable: Vec<String> = Vec::new(),
    }
}

impl Tried {
    /// `has(name)`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.unwritable.iter().any(|n| n == name)
    }

    /// `with(name)`.
    #[must_use]
    pub fn with(&self, name: &str) -> Self {
        let mut unwritable = self.unwritable.clone();
        if !self.has(name) {
            unwritable.push(name.to_string());
            unwritable.drain(..unwritable.len().saturating_sub(KEEP));
        }
        Self { unwritable }
    }
}
