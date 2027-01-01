//! Where the Rust preview keeps its files, and the wall between that and the Kotlin app's data.
//!
//! The Kotlin app ships, and its data folder is a person's decks, guides, keys and sync identity. Until the Rust
//! app reads all of it, it must never write a byte there (`docs/perf/RUST-PLAN.md` §1). This crate is that rule as
//! code. A [`DataRoot`] is made only by [`DataRoot::open`], from this process's environment (and, for other crates'
//! tests, by [`DataRoot::open_at`], in the system's temporary folder only); it refuses any folder that is, is inside,
//! or holds a folder the Kotlin app uses, and its files are read and written through its own methods, each checked
//! again as it is used. Nothing outside this crate can check that a caller keeps to those doors: a file opened by a
//! path of its own making is not behind the wall.
//!
//! The Kotlin app has no setting for its folder (`Platform.dataDir`), so it cannot be told to keep away from the
//! preview: the preview keeps away from it. The checks are layered, because the environment can lie (a changed
//! `HOME`, a link, a mount) and each layer catches what another cannot:
//!
//! 1. **The path's own text.** Absolute, plain and local, read by [`lexical`]'s rules. No `..`, no share, no device,
//!    none of the spellings Windows folds into another name.
//! 2. **Names.** No part of the path may be named for the Kotlin app ([`production_name`]), wherever it is. This is
//!    the only rule that catches a sync folder or a backup a person put somewhere of their own choosing.
//! 3. **Kotlin's folders.** The folders the Kotlin app, its installer and its tools write, computed the way Kotlin
//!    computes them from the same variables and under every folder the JVM may take as home ([`production_roots`]):
//!    the preview may not be one, be inside one, or hold one.
//! 4. **The real folder.** The path with every link resolved is put through 2 and 3 again, and, on Linux and the
//!    Mac, compared with Kotlin's folders by device and number too, which a mount does not hide.
//! 5. **What is in it.** A folder that holds files and not the preview's own marker is not the preview's, whatever
//!    it is called; and a folder that holds the Kotlin app's lock or database, at its top or further down, is the
//!    Kotlin app's, marker or not.
//!
//! Everything fails closed: when the home folder is unknown, a variable is not text, or the file system will not
//! say, the answer is a refusal.
//!
//! **On Android** (`docs/rust/R5.md`) no variable names a folder: the system gives each app one folder of its own, which
//! no other app may read, and the Kotlin APK's is `com.kaiharimoto.mastertool`'s. The preview's Android app hands in the
//! folder the system gave it ([`DataRoot::open_android`]), and the same layers hold: it must be an app's own files
//! folder by its shape ([`android_plan`]), no part of it may be named for the Kotlin app (which refuses the Kotlin APK's
//! application id and every id under `com.kaiharimoto.` or `info.kaiharimoto.`), it may not be inside or hold the Kotlin
//! APK's folders, and the preview's folder is a folder of its own inside it, made, marked and inspected as on a desk.
//!
//! **The app itself** (the `switched` feature, `docs/rust/R8.md`) takes the Kotlin app's place and opens the Kotlin app's own folder,
//! where Kotlin decides it is and nowhere else. `neue_store::start` keeps a copy of what is there before a byte of it is written.
//! Only the release and the switch's trial are built with it (`cargo xtask`'s packaging test), and a test build refuses the folder
//! whatever it is built with.
//!
//! There is no network in this crate or in any crate of the workspace before the stage that builds sync:
//! `cargo xtask deps` refuses a network package in the dependency graph, and `clippy.toml` refuses `std::net`.
//! "Cloud writes disabled" is a property of the build, not a setting.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

pub mod halves;
pub mod lexical;
pub mod line;
pub mod lock;
pub mod names;
mod settled;
pub mod together;

use lexical::{Lexical, fold};
use line::When;
#[cfg(any(test, feature = "testing"))]
pub use settled::refusing;
pub use settled::settled;

/// Whether this was built for other crates' tests (the `testing` feature): a data folder outside the system's temporary one is
/// then refused, so an app built so opens nobody's data. The apps refuse to be built so for a release.
pub const FOR_TESTS: bool = cfg!(feature = "testing");

/// `Sync.STORE_MARK`: the file in a folder of this device's that says which folder sync last agreed with. It never travels, and whoever
/// empties the folder leaves it.
pub const STORE_MARK: &str = ".agreed";

/// Names the preview's data folder, instead of the default. It passes every check the default passes.
pub const DIR_ENV: &str = "NEUE_RS_DATA_DIR";

/// The preview's folder name on Windows and on a Mac.
pub const FOLDER: &str = "NeueRsPreview";

/// The preview's folder name on Linux.
pub const FOLDER_LINUX: &str = "neue-rs-preview";

/// The file that marks a folder as the preview's. A folder with files and without it is never used.
pub const MARKER: &str = "neue-rs-preview.json";

const MARKER_TEXT: &str = "{\"what\":\"Neue (Rust preview) data folder\",\"format\":1}\n";

/// A desktop system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Windows.
    Windows,
    /// macOS.
    Mac,
    /// Linux.
    Linux,
}

impl Os {
    /// The system this was compiled for, when the preview runs on it.
    #[must_use]
    pub fn host() -> Option<Self> {
        if cfg!(target_os = "windows") {
            Some(Self::Windows)
        } else if cfg!(target_os = "macos") {
            Some(Self::Mac)
        } else if cfg!(target_os = "linux") {
            Some(Self::Linux)
        } else {
            None
        }
    }
}

/// A variable of the environment as the decision needs it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Var {
    /// Not set.
    #[default]
    Unset,
    /// Set, to this text. Empty text is set: Kotlin takes a blank variable as it is.
    Text(String),
    /// Set to something that is not text. Nothing can be decided from it.
    Unreadable,
}

impl Var {
    fn of(name: &str) -> Self {
        match std::env::var_os(name) {
            None => Self::Unset,
            Some(value) => value.into_string().map_or(Self::Unreadable, Self::Text),
        }
    }

    fn text(&self, name: &str) -> Result<Option<&str>, Refusal> {
        match self {
            Self::Unset => Ok(None),
            Self::Text(text) => Ok(Some(text)),
            Self::Unreadable => Err(Refusal::Unknown { what: format!("{name} is set to something that is not text") }),
        }
    }
}

/// Everything outside the code that decides where the folders are. Tests write one by hand, for any system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Env {
    /// The system.
    pub os: Os,
    /// The home folder: `HOME`, or `USERPROFILE` on Windows.
    pub home: Var,
    /// `APPDATA` (Windows).
    pub appdata: Var,
    /// `LOCALAPPDATA` (Windows).
    pub local_appdata: Var,
    /// `XDG_DATA_HOME` (Linux).
    pub xdg_data_home: Var,
    /// `XDG_CONFIG_HOME` (Linux).
    pub xdg_config_home: Var,
    /// [`DIR_ENV`]: the folder the person chose for the preview.
    pub chosen: Var,
    /// The working directory, which Kotlin resolves a relative variable against.
    pub working: Var,
    /// Other folders the JVM may take as home (`user.home`), beside the variable: the password entry's home on
    /// Linux, `/Users/<user>` on the Mac, `HOMEDRIVE` and `HOMEPATH` on Windows. Kotlin's folders are computed under
    /// each, as well as under the variable.
    pub other_homes: Vec<String>,
    /// Whether a folder on a share may be one of these: for the app itself alone, and there only once its own is known to be (B1601).
    pub shares: bool,
}

impl Env {
    /// The environment of this process.
    pub fn of_process() -> Result<Self, Refusal> {
        let os = Os::host().ok_or(Refusal::Unsupported)?;
        let working = match std::env::current_dir() {
            Ok(dir) => dir.into_os_string().into_string().map_or(Var::Unreadable, Var::Text),
            Err(_) => Var::Unset,
        };
        Ok(Self {
            os,
            home: Var::of(if os == Os::Windows { "USERPROFILE" } else { "HOME" }),
            appdata: Var::of("APPDATA"),
            local_appdata: Var::of("LOCALAPPDATA"),
            xdg_data_home: Var::of("XDG_DATA_HOME"),
            xdg_config_home: Var::of("XDG_CONFIG_HOME"),
            chosen: Var::of(DIR_ENV),
            working,
            other_homes: other_homes(os),
            shares: false,
        })
    }

    /// `text` read as a folder of this environment.
    fn reads(&self, text: &str) -> Result<Lexical, Refusal> {
        if self.shares { Lexical::read_there(self.os, text) } else { Lexical::read(self.os, text) }
    }

    fn home(&self) -> Result<Lexical, Refusal> {
        let name = if self.os == Os::Windows { "USERPROFILE" } else { "HOME" };
        let text = self
            .home
            .text(name)?
            .ok_or_else(|| Refusal::Unknown { what: format!("{name} is not set, so the home folder is unknown") })?;
        self.reads(text).map_err(|_| Refusal::Unknown { what: format!("{name} is not an absolute folder: {text:?}") })
    }
}

/// The other folders the JVM may take as home on `os`, as this process sees them; each that cannot be read is left out,
/// since the variable's home is required and these only add folders to refuse.
fn other_homes(os: Os) -> Vec<String> {
    let text = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    match os {
        Os::Windows => match (text("HOMEDRIVE"), text("HOMEPATH")) {
            (Some(drive), Some(path)) => vec![format!("{drive}{path}")],
            _ => Vec::new(),
        },
        Os::Mac => {
            text("USER").or_else(|| text("LOGNAME")).map(|user| vec![format!("/Users/{user}")]).unwrap_or_default()
        }
        Os::Linux => password_homes(),
    }
}

/// The homes `/etc/passwd` gives this process's user, found by the owner of `/proc/self` (W3: the JVM reads the
/// password entry, not `HOME`). Users the system keeps elsewhere are not read here.
#[cfg(unix)]
fn password_homes() -> Vec<String> {
    use std::os::unix::fs::MetadataExt;
    let Ok(me) = fs::metadata("/proc/self").map(|metadata| metadata.uid()) else { return Vec::new() };
    let Ok(passwd) = fs::read_to_string("/etc/passwd") else { return Vec::new() };
    passwd
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let uid = fields.get(2)?.parse::<u32>().ok()?;
            (uid == me).then(|| fields.get(5).map(|home| (*home).to_string())).flatten()
        })
        .collect()
}

#[cfg(not(unix))]
fn password_homes() -> Vec<String> {
    Vec::new()
}

/// How a folder stands to one of the Kotlin app's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// It is the folder, or inside it.
    Within,
    /// It holds the folder: anything done to the whole of it would reach the Kotlin app's files.
    Holds,
}

/// Why a folder is not the preview's to use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The preview does not run on this system yet.
    Unsupported,
    /// Something the decision needs could not be known. Not knowing is a refusal.
    Unknown {
        /// What.
        what: String,
    },
    /// The folder's text is not an absolute, plain, local path.
    Malformed {
        /// The text.
        path: String,
        /// What is wrong with it.
        why: &'static str,
    },
    /// A part of the path is named for the Kotlin app.
    ProductionName {
        /// The path.
        path: String,
        /// The part.
        part: String,
    },
    /// The folder is one the Kotlin app uses, is inside one, or holds one.
    ProductionRoot {
        /// The path.
        path: String,
        /// The Kotlin app's folder.
        root: String,
        /// How they stand.
        relation: Relation,
    },
    /// The folder holds a file the Kotlin app writes.
    Fingerprint {
        /// The folder.
        path: String,
        /// The file.
        file: String,
    },
    /// The folder holds files and is not marked as the preview's.
    NotOurs {
        /// The folder.
        path: String,
    },
    /// A path inside the data folder that would leave it.
    Outside {
        /// The path asked for.
        path: String,
    },
    /// The file system would not say, or would not do it.
    Io {
        /// The path.
        path: String,
        /// The system's words.
        error: String,
    },
    /// The folder is on a share, and the line to it was cut since it was held, or never stood: nothing is written there before it is held anew.
    Cut,
    /// A file was written and could not take its place, as where another program has the one there open: that one is as it was.
    Held {
        /// The one there.
        path: String,
        /// The system's words.
        error: String,
    },
}

/// Whose folder a refusal speaks of.
const WHOSE: &str = if cfg!(feature = "switched") { "Neue Master Tool" } else { "the preview" };

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(f, "{WHOSE} keeps no files on this system yet"),
            Self::Unknown { what } => write!(f, "{WHOSE}'s data folder cannot be decided: {what}"),
            // As it is written and not as Rust writes it, with each of its strokes twice (B1601).
            Self::Malformed { path, why } if *why == lexical::NETWORK => {
                write!(f, "Neue cannot keep its data on a network drive yet. Nothing was changed. Its folder: {path}")
            }
            Self::Malformed { path, why } if *why == lexical::NO_SHARE => {
                write!(f, "Neue cannot keep its data in a network folder of this kind. Nothing was changed. Its folder: {path}")
            }
            Self::Malformed { path, why } => write!(f, "{path:?} cannot be {WHOSE}'s data folder: {why}"),
            Self::ProductionName { path, part } => {
                write!(
                    f,
                    "{path:?} cannot be {WHOSE}'s data folder: {part:?} is named for the Kotlin app, whose files the preview never touches"
                )
            }
            Self::ProductionRoot { path, root, relation: Relation::Within } => {
                write!(f, "{path:?} cannot be {WHOSE}'s data folder: it is in {root:?}, which the Kotlin app uses")
            }
            Self::ProductionRoot { path, root, relation: Relation::Holds } => {
                write!(f, "{path:?} cannot be {WHOSE}'s data folder: it holds {root:?}, which the Kotlin app uses")
            }
            Self::Fingerprint { path, file } => {
                write!(f, "{path:?} cannot be {WHOSE}'s data folder: it holds {file:?}, which the Kotlin app writes")
            }
            Self::NotOurs { path } => {
                write!(
                    f,
                    "{path:?} cannot be {WHOSE}'s data folder: it holds files and no {MARKER}, so it is somebody else's"
                )
            }
            Self::Outside { path } => write!(f, "{path:?} would leave {WHOSE}'s data folder"),
            Self::Cut => f.write_str(
                "the network drive with Neue's folder was away, and nothing is written there before Neue holds the folder again",
            ),
            Self::Io { path, error } => write!(f, "{path:?} cannot be used: {}", system_words(error)),
            Self::Held { path, error } => write!(f, "{path:?} could not be replaced: {}", system_words(error)),
        }
    }
}

impl std::error::Error for Refusal {}

/// The name of the Kotlin app this part carries, when it carries one.
///
/// Matched anywhere in the part, without regard to case, and with spaces, hyphens, underscores and dots taken out, so
/// a renamed copy (`NeueMasterTool-backup`) and every spelling the app's folders, installer and menu use (`Neue Master
/// Tool`, `neue-master-tool`, `neue_master_tool`) are somebody's data. Its Android and Mac identifiers keep their dots
/// (`com.kaiharimoto.`, `info.kaiharimoto.`), since a person's own folder may be called after them.
#[must_use]
pub fn production_name(part: &str) -> Option<&'static str> {
    const SPELLED: [&str; 2] = ["neuemastertool", "mastertoolstudio"];
    const DOTTED: [&str; 2] = ["com.kaiharimoto.", "info.kaiharimoto."];
    let folded = fold(part);
    let squeezed: String = folded.chars().filter(|c| !matches!(c, ' ' | '-' | '_' | '.')).collect();
    SPELLED
        .into_iter()
        .find(|name| squeezed.contains(name))
        .or_else(|| DOTTED.into_iter().find(|name| folded.contains(name)))
}

/// Files the Kotlin app writes at the top of its data folder. A folder that holds one is, or was, the Kotlin app's.
fn fingerprint(file: &str) -> bool {
    let folded = fold(file);
    folded == "neue.lock" || folded.starts_with("kai_master_tool.db") || folded.starts_with("neue-kai_master_tool.db")
}

fn named(path: &Lexical) -> Result<(), Refusal> {
    if let Some(part) = path.parts().iter().find(|part| production_name(part).is_some()) {
        return Err(Refusal::ProductionName { path: path.text(), part: part.clone() });
    }
    // Kotlin's own tests delete `app/neue/build/test-home` whole before each run, and set `XDG_DATA_HOME` inside it.
    let folded: Vec<String> = path.parts().iter().map(|part| fold(part)).collect();
    if folded.windows(3).any(|three| three == ["neue", "build", "test-home"]) {
        return Err(Refusal::ProductionName { path: path.text(), part: "neue/build/test-home".to_string() });
    }
    Ok(())
}

/// A folder as Kotlin's `File(parent, child)` makes it, from a variable Kotlin takes as it is.
///
/// Kotlin does not follow the XDG rule: a blank `XDG_DATA_HOME` is the file system's root, and a relative one is
/// resolved against the working directory. A resolver that "did XDG properly" would compute another folder than
/// the one Kotlin really uses, and so fail to refuse it.
fn as_kotlin_joins(env: &Env, parent: &str, name: &str) -> Result<Lexical, Refusal> {
    let unknown = |what: String| Refusal::Unknown { what };
    let absolute = match env.os {
        Os::Windows => {
            let unified = parent.replace('/', "\\");
            let has_drive = unified.as_bytes().get(1) == Some(&b':') && unified.as_bytes().get(2) == Some(&b'\\');
            if has_drive || unified.starts_with("\\\\") {
                unified
            } else {
                let working = env.working.text("the working directory")?.ok_or_else(|| {
                    unknown(format!("{name} is {parent:?}, and the working directory it is relative to is unknown"))
                })?;
                if unified.is_empty() || unified.starts_with('\\') {
                    // Relative to the current drive's root.
                    let drive = working.get(..2).filter(|d| d.ends_with(':')).ok_or_else(|| {
                        unknown(format!("{name} is {parent:?}, and the working directory has no drive"))
                    })?;
                    format!("{drive}\\{}", unified.trim_start_matches('\\'))
                } else {
                    format!("{working}\\{unified}")
                }
            }
        }
        Os::Mac | Os::Linux => {
            if parent.is_empty() || parent.starts_with('/') {
                format!("/{}", parent.trim_start_matches('/'))
            } else {
                let working = env.working.text("the working directory")?.ok_or_else(|| {
                    unknown(format!("{name} is {parent:?}, and the working directory it is relative to is unknown"))
                })?;
                format!("{working}/{parent}")
            }
        }
    };
    env.reads(&absolute).map_err(|why| match why {
        Refusal::Malformed { why: lexical::NO_SHARE, .. } => why,
        _ => unknown(format!("{name} is {parent:?}, which does not name a folder that can be compared")),
    })
}

/// Every folder the Kotlin app, its installer and its tools write as their own, for this environment.
///
/// The data folder is computed exactly as `Platform.dataDir` computes it, and also from the home folder, since the
/// JVM's own idea of home (`user.home`) need not be the variable's. Beside it: where the installer puts the program,
/// the folders the app registers itself to start from, and the studio's store.
pub fn production_roots(env: &Env) -> Result<Vec<Lexical>, Refusal> {
    let mut roots = roots_for_home(env, &env.home()?)?;
    for other in &env.other_homes {
        // An other home that is not an absolute folder adds nothing: the variable's home is the one required.
        let Ok(home) = env.reads(other) else { continue };
        for root in roots_for_home(env, &home)? {
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
    }
    Ok(roots)
}

/// Kotlin's folders for one home, and the ones the environment's variables name.
fn roots_for_home(env: &Env, home: &Lexical) -> Result<Vec<Lexical>, Refusal> {
    let home = home.clone();
    let under = |base: &Lexical, parts: &[&str]| parts.iter().fold(base.clone(), |path, part| path.child(part));
    let mut roots = Vec::new();
    match env.os {
        Os::Windows => {
            let startup = ["Microsoft", "Windows", "Start Menu", "Programs", "Startup"];
            let roaming = under(&home, &["AppData", "Roaming"]);
            let local = under(&home, &["AppData", "Local"]);
            roots.push(roaming.child("NeueMasterTool"));
            roots.push(local.child("NeueMasterTool"));
            roots.push(under(&roaming, &startup));
            // `Platform.dataDir` is `APPDATA ?: <home>/AppData/Roaming`; the keeper's entry is under
            // `APPDATA.orEmpty()`, which for an unset variable is the root of the working directory's drive.
            let appdata = env.appdata.text("APPDATA")?;
            if let Some(appdata) = appdata {
                roots.push(as_kotlin_joins(env, appdata, "APPDATA")?.child("NeueMasterTool"));
            }
            roots.push(under(&as_kotlin_joins(env, appdata.unwrap_or(""), "APPDATA")?, &startup));
            if let Some(local_appdata) = env.local_appdata.text("LOCALAPPDATA")? {
                roots.push(as_kotlin_joins(env, local_appdata, "LOCALAPPDATA")?.child("NeueMasterTool"));
            }
        }
        Os::Mac => {
            roots.push(under(&home, &["Library", "Application Support", "NeueMasterTool"]));
            roots.push(under(&home, &["Library", "LaunchAgents"]));
        }
        Os::Linux => {
            roots.push(under(&home, &[".local", "share", "neue-master-tool"]));
            if let Some(data_home) = env.xdg_data_home.text("XDG_DATA_HOME")? {
                roots.push(as_kotlin_joins(env, data_home, "XDG_DATA_HOME")?.child("neue-master-tool"));
            }
            roots.push(under(&home, &[".config", "autostart"]));
            if let Some(config_home) = env.xdg_config_home.text("XDG_CONFIG_HOME")? {
                roots.push(as_kotlin_joins(env, config_home, "XDG_CONFIG_HOME")?.child("autostart"));
            }
        }
    }
    roots.push(under(&home, &[".cache", "mastertool-studio"]));
    Ok(roots)
}

/// Checks 2 and 3 of the module's list, on a path already read.
fn allowed(path: &Lexical, roots: &[Lexical]) -> Result<(), Refusal> {
    named(path)?;
    clear_of(path, roots)
}

/// Check 3 alone, for a folder taken over, which is named for the Kotlin app because it was its own.
fn clear_of(path: &Lexical, roots: &[Lexical]) -> Result<(), Refusal> {
    for root in roots {
        if path.is_within(root) {
            return Err(Refusal::ProductionRoot { path: path.text(), root: root.text(), relation: Relation::Within });
        }
        if root.is_within(path) {
            return Err(Refusal::ProductionRoot { path: path.text(), root: root.text(), relation: Relation::Holds });
        }
    }
    Ok(())
}

/// Checks 2 and 3 for a folder on the way to the preview's, made because it was missing: it may hold Kotlin's folders, as
/// `~/.local` does on a computer that never had one, but may not be one or be inside one.
fn on_the_way(path: &Lexical, roots: &[Lexical]) -> Result<(), Refusal> {
    named(path)?;
    match roots.iter().find(|root| path.is_within(root)) {
        Some(root) => Err(Refusal::ProductionRoot { path: path.text(), root: root.text(), relation: Relation::Within }),
        None => Ok(()),
    }
}

/// Makes one folder that only the person who runs the app may open, on Linux and the Mac. On Windows a folder takes the
/// rights of the one it is in, and the person's own folders are theirs alone already.
fn make_private(path: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// A data folder an earlier build left open to other people of this computer, closed to them. What is in it is reached
/// through it alone. A disk that keeps no such rights says no, and the folder is used as it is.
#[cfg(unix)]
fn close_to_others(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(mode) = fs::metadata(path).map(|metadata| metadata.permissions().mode()) else { return };
    if mode & 0o077 != 0 {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode & 0o700));
    }
}

#[cfg(not(unix))]
fn close_to_others(_: &Path) {}

/// Where the preview's data folder would be for `env`, by the path's text alone: nothing on disk is read or made.
///
/// The folder [`DIR_ENV`] names when it is set, else `%LOCALAPPDATA%\NeueRsPreview`,
/// `~/Library/Application Support/NeueRsPreview`, or `$XDG_DATA_HOME/neue-rs-preview` when that variable is an
/// absolute folder and `~/.local/share/neue-rs-preview` when it is not.
pub fn plan(env: &Env) -> Result<Lexical, Refusal> {
    // Kotlin's folders first: when they cannot be known, nothing is allowed.
    let roots = production_roots(env)?;
    let candidate = match env.chosen.text(DIR_ENV)? {
        Some(chosen) => Lexical::read(env.os, chosen)?,
        None => match env.os {
            Os::Windows => {
                let local = env
                    .local_appdata
                    .text("LOCALAPPDATA")?
                    .ok_or_else(|| Refusal::Unknown { what: "LOCALAPPDATA is not set".to_string() })?;
                Lexical::read(env.os, local)?.child(FOLDER)
            }
            Os::Mac => env.home()?.child("Library").child("Application Support").child(FOLDER),
            Os::Linux => {
                let base = match env.xdg_data_home.text("XDG_DATA_HOME")? {
                    Some(data_home) if data_home.starts_with('/') => Lexical::read(env.os, data_home)?,
                    _ => env.home()?.child(".local").child("share"),
                };
                base.child(FOLDER_LINUX)
            }
        },
    };
    allowed(&candidate, &roots)?;
    Ok(candidate)
}

/// The home folder the JVM would have, which `Platform.dataDir` starts from: on Linux the password entry's, where it names one, and
/// not `HOME`.
fn jvms_home(env: &Env) -> Result<Lexical, Refusal> {
    let entry = env.other_homes.iter().find(|home| env.os == Os::Linux && home.len() > 1);
    entry.map_or_else(|| env.home(), |home| env.reads(home))
}

/// Where a computer keeps what goes with a data folder on a share, below the folder for what does not travel.
const KEPT_HERE: &str = "NeueKept";

/// A folder's path as a name, the same for every spelling that Windows takes for one.
fn print_of(folder: &Lexical) -> String {
    let sum = |sum: u64, byte: u8| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    format!("{:016x}", fold(&folder.text()).bytes().fold(0xcbf2_9ce4_8422_2325, sum))
}

/// The Kotlin app's data folder below `home`, where no variable names another.
fn kotlins_below(os: Os, home: &Lexical) -> Lexical {
    let parts: &[&str] = match os {
        Os::Windows => &["AppData", "Roaming", "NeueMasterTool"],
        Os::Mac => &["Library", "Application Support", "NeueMasterTool"],
        Os::Linux => &[".local", "share", "neue-master-tool"],
    };
    parts.iter().fold(home.clone(), |path, part| path.child(part))
}

/// The one folder the Kotlin app keeps its data in for `env`, exactly as `Platform.dataDir` decides it.
fn kotlins_folder(env: &Env) -> Result<Lexical, Refusal> {
    let named = match env.os {
        Os::Windows => env.appdata.text("APPDATA")?.map(|base| (base, "APPDATA", "NeueMasterTool")),
        Os::Mac => None,
        Os::Linux => env.xdg_data_home.text("XDG_DATA_HOME")?.map(|base| (base, "XDG_DATA_HOME", "neue-master-tool")),
    };
    match named {
        Some((base, name, folder)) => Ok(as_kotlin_joins(env, base, name)?.child(folder)),
        None => Ok(kotlins_below(env.os, &jvms_home(env)?)),
    }
}

/// Makes the Kotlin app's folder for somebody new. Where something is there already nothing is made, a link to a folder that is
/// away included: that folder went with its drive, and an empty one in its place would look like every deck lost.
fn make_for_somebody_new(env: &Env, folder: &Lexical) -> Result<(), Refusal> {
    let there = |folder: &Lexical| fs::symlink_metadata(folder.text()).is_ok();
    if there(folder) {
        return Ok(());
    }
    // Data under another home than this start's is somebody's, who would find an empty app.
    let homes = env.other_homes.iter().filter_map(|home| env.reads(home).ok()).chain([env.home()?]);
    if let Some(other) = homes.map(|home| kotlins_below(env.os, &home)).find(|other| there(other)) {
        return Err(Refusal::Unknown {
            what: format!(
                "there is one at {:?}, and this start would make an empty one at {:?}",
                other.text(),
                folder.text()
            ),
        });
    }
    let mut missing = vec![folder.clone()];
    let mut above = folder.parent();
    while let Some(folder) = above.filter(|folder| !there(folder)) {
        above = folder.parent();
        missing.push(folder);
    }
    for folder in missing.iter().rev() {
        let path = PathBuf::from(folder.text());
        match make_private(&path) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(io(&path, &error)),
            _ => {}
        }
    }
    Ok(())
}

/// The Kotlin APK's application id (`app/androidApp`), whose folders on Android are the Kotlin app's.
pub const KOTLIN_APK: &str = "com.kaiharimoto.mastertool";

/// The preview's data folder on Android, by the path's text alone: the folder [`FOLDER_LINUX`] inside `files`, the app's
/// own files folder as the system names it (`Context.getFilesDir`): `/data/user/<user>/<id>/files`, or
/// `/data/data/<id>/files` as the first user's is also reached. Anything else is refused, as is an application id named
/// for the Kotlin app or not shaped as one. Android's paths are read by Linux's rules.
pub fn android_plan(files: &str) -> Result<Lexical, Refusal> {
    let path = Lexical::read(Os::Linux, files)?;
    android_shape(&path, 0)?;
    named(&path)?;
    let planned = path.child(FOLDER_LINUX);
    allowed(&planned, &android_roots(&planned))?;
    Ok(planned)
}

/// Whether `path` is an app's own files folder on Android, with `extra` parts below it: `/data/user/<user>/<id>/files`
/// or `/data/data/<id>/files`.
fn android_shape(path: &Lexical, extra: usize) -> Result<(), Refusal> {
    let refused = || Refusal::Malformed { path: path.text(), why: "it is not an app's own files folder on Android" };
    let parts = path.parts();
    let id_at = match parts {
        [data, user, number, ..] if data == "data" && user == "user" && is_number(number) => 3,
        [data, data_too, ..] if data == "data" && data_too == "data" => 2,
        _ => return Err(refused()),
    };
    if parts.len() != id_at + 2 + extra || parts[id_at + 1] != "files" || !application_id(&parts[id_at]) {
        return Err(refused());
    }
    Ok(())
}

/// A user's number on Android: digits alone.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// An application id as Android allows one: two or more parts split by dots, each a letter and then letters, digits and
/// underscores.
fn application_id(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|part| {
            part.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// The Kotlin APK's own folders for the user `path` belongs to and the first user, as the system names them both ways.
fn android_roots(path: &Lexical) -> Vec<Lexical> {
    let mut texts = vec![format!("/data/data/{KOTLIN_APK}"), format!("/data/user/0/{KOTLIN_APK}")];
    if let [data, user, number, ..] = path.parts()
        && data == "data"
        && user == "user"
        && number != "0"
    {
        texts.push(format!("/data/user/{number}/{KOTLIN_APK}"));
    }
    texts.iter().filter_map(|text| Lexical::read(Os::Linux, text).ok()).collect()
}

/// The Kotlin APK's own files folder and the one beside it where Android keeps its library, by the path's text alone: `files` as the
/// system names it (`Context.getFilesDir`), and only under [`KOTLIN_APK`].
#[cfg(any(test, target_os = "android"))]
fn android_taken(files: &str) -> Result<(Lexical, Lexical), Refusal> {
    let path = Lexical::read(Os::Linux, files)?;
    android_shape(&path, 0)?;
    let refused = || Refusal::Malformed { path: path.text(), why: "it is not Neue Master Tool's own files folder" };
    let own = path.parent().filter(|own| own.parts().last().is_some_and(|id| id == KOTLIN_APK)).ok_or_else(refused)?;
    Ok((path.clone(), own.child("databases")))
}

/// Whether `relative` is the Kotlin app's library or lies beside it under its name: its journals, and one set aside as damaged.
fn is_the_librarys(relative: &str) -> bool {
    relative.starts_with("kai_master_tool.db") && !relative.contains('/')
}

/// A system's words for a person: without the number Rust's own put after them, nor the full stop Windows ends with, so that they
/// are the words Java gives the Kotlin app.
#[must_use]
pub fn system_words(error: &str) -> &str {
    let words = error.rsplit_once(" (os error ").filter(|(_, n)| n.ends_with(')')).map_or(error, |(words, _)| words);
    words.strip_suffix('.').unwrap_or(words)
}

impl Refusal {
    /// Whether the disk or a quota had no room.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.number().is_some_and(|n| {
            matches!(io::Error::from_raw_os_error(n).kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded)
        })
    }

    /// The system's own number of what went wrong.
    fn number(&self) -> Option<i32> {
        let Self::Io { error, .. } = self else { return None };
        error.rsplit_once(" (os error ").and_then(|(_, n)| n.strip_suffix(')')?.parse().ok())
    }

    /// [`is_anothers`], of this refusal.
    fn is_taken(&self) -> bool {
        is_anothers(self.number())
    }
}

/// The name of the file that is written before it takes `relative`'s place: one no other write of this process has, so two threads never
/// write into one. Its ending is the one the Kotlin app's sync passes over: one left by an app that was ended would go to every device as a
/// file of its own (B850).
fn beside(relative: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!("{relative}.writing-{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// `inItsPlace`: `from` put where `to` is in one step, or refused with `to` as it was. Another program that holds the file on Windows
/// refuses the step: it is tried again for a moment, as a virus scanner lets go of it. Nothing is deleted to make room (B1082).
///
/// # Errors
///
/// The system's, of the last try.
pub fn in_its_place(from: &Path, to: &Path) -> io::Result<()> {
    placed(from, to, || std::thread::sleep(Duration::from_millis(40)))
}

/// `once`, tried again for up to ten seconds while Windows says that the file is another program's: a virus scanner looks at every file as
/// it is written, and a folder cannot be given another name while one file in it is open. Any other fault is given at once, and on other
/// systems every fault. For the long work of a start, a way back or an update, which must not end at one such moment. Never on the
/// window's thread.
///
/// # Errors
///
/// The last try's.
pub fn once_let_go<T>(once: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let_go(once, std::thread::sleep)
}

/// A short wait first, since a scanner that holds every one of thousands of files does so for a moment each; then twice as long each time.
fn let_go<T>(mut once: impl FnMut() -> io::Result<T>, mut wait: impl FnMut(Duration)) -> io::Result<T> {
    let (mut next, mut waited) = (Duration::from_millis(5), Duration::ZERO);
    while waited < Duration::from_secs(10) {
        match once() {
            Err(error) if is_anothers(error.raw_os_error()) => wait(next),
            went => return went,
        }
        waited += next;
        next = (next * 2).min(Duration::from_millis(100));
    }
    once()
}

/// The file `path` removed, [`once_let_go`]. One that went while it was waited for is removed.
///
/// # Errors
///
/// The last try's.
pub fn removed_once_let_go(path: &Path) -> io::Result<()> {
    once_let_go(removes(|| fs::remove_file(path)))
}

/// `remove` as it is asked again: what was held and is gone by the next try was being removed already, and that is no fault.
fn removes(mut remove: impl FnMut() -> io::Result<()>) -> impl FnMut() -> io::Result<()> {
    let mut held = false;
    move || match remove() {
        Err(error) if held && error.kind() == io::ErrorKind::NotFound => Ok(()),
        went => {
            held = went.is_err();
            went
        }
    }
}

/// Whether a system's number says on Windows that the file is another's just now: refused, shared with nobody, or a part of it locked. No
/// other system has such a moment, and there the numbers are other faults'.
fn is_anothers(number: Option<i32>) -> bool {
    cfg!(any(windows, test)) && matches!(number, Some(5 | 32 | 33))
}

/// `insist`: `write`, tried again for half a minute where another program holds the file: for work that took hours or money, which must
/// not end at one refusal. Any other fault, a full disk among them, is given at once. Never on the window's thread.
///
/// # Errors
///
/// The last try's.
pub fn insist(write: impl FnMut() -> Result<(), Refusal>) -> Result<(), Refusal> {
    insisted(write, || std::thread::sleep(Duration::from_secs(1)))
}

fn insisted(mut write: impl FnMut() -> Result<(), Refusal>, mut wait: impl FnMut()) -> Result<(), Refusal> {
    for _ in 0..29 {
        match write() {
            Err(Refusal::Held { .. }) => wait(),
            went => return went,
        }
    }
    write()
}

fn placed(from: &Path, to: &Path, mut wait: impl FnMut()) -> io::Result<()> {
    for _ in 0..3 {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        wait();
    }
    fs::rename(from, to)
}

/// `once`, and again a few times where the file was another's just then.
fn read_again<T>(mut once: impl FnMut() -> Result<T, Refusal>, mut wait: impl FnMut()) -> Result<T, Refusal> {
    for _ in 0..10 {
        match once() {
            Err(refused) if refused.is_taken() => wait(),
            went => return went,
        }
    }
    once()
}

fn io(path: &Path, error: &io::Error) -> Refusal {
    Refusal::Io { path: path.display().to_string(), error: error.to_string() }
}

/// How many links whose targets are missing [`resolved`] follows before it calls them a loop, as the systems do.
const LINKS: usize = 40;

/// Whether `folder` is one of the Kotlin app's own data folders on this machine, lies inside one, or holds one: by
/// every home the JVM may take and every spelling of the app's name, and on Unix by identity too, so a second path to
/// the same folder is known. The copy check (`neue_store::check`) reads a copy of kai's data and refuses the folder the
/// app itself writes.
///
/// # Errors
///
/// The environment or the folder cannot be read as the wall reads them.
pub fn is_kotlins_folder(folder: &Path) -> Result<bool, Refusal> {
    let env = Env::of_process()?;
    let real = resolved(env.os, folder)?;
    let roots = production_roots(&env)?;
    if roots.iter().any(|root| real.is_within(root) || root.is_within(&real)) {
        return Ok(true);
    }
    let mine = identity(folder);
    Ok(mine.is_some() && roots.iter().any(|root| identity(Path::new(&root.text())) == mine))
}

/// Where `path` stands once every link is resolved, as the system says it. Windows opens the file to say so. One whose place another
/// takes in that moment it keeps, until whoever opened it lets go, in a folder of the disk's own (`\$Extend\$Deleted`), and says that:
/// what is there under the name now is asked for again (B1413).
///
/// # Errors
///
/// Nothing is there, or it may not be looked at.
pub fn standing(path: &Path) -> io::Result<PathBuf> {
    stood(|| fs::canonicalize(path), || std::thread::sleep(Duration::from_millis(2)))
}

fn stood(mut once: impl FnMut() -> io::Result<PathBuf>, mut wait: impl FnMut()) -> io::Result<PathBuf> {
    let gone = |said: &io::Result<PathBuf>| match said {
        Ok(real) => real.to_string_lossy().contains(r"\$Extend\$Deleted\"),
        Err(error) => matches!(error.raw_os_error(), Some(5 | 32 | 33)),
    };
    for _ in 0..10 {
        let said = once();
        if !(cfg!(any(windows, test)) && gone(&said)) {
            return said;
        }
        wait();
    }
    once()
}

/// The path with every link resolved: the deepest part of it that exists is resolved by the file system, and the
/// parts that do not exist yet are added to that.
///
/// A link whose target is missing is there, and is not a name that does not exist yet: a file made through it is
/// made at its target. So it is read as its target, and that is resolved in turn.
fn resolved(os: Os, path: &Path) -> Result<Lexical, Refusal> {
    resolved_by(path, |text| Lexical::read(os, text))
}

/// The same of a folder that may be on a share: a drive that leads to one, whose real path is `\\\\server\\share`.
fn resolved_there(os: Os, path: &Path) -> Result<Lexical, Refusal> {
    resolved_by(path, |text| Lexical::read_there(os, text))
}

fn resolved_by(path: &Path, reads: impl Fn(&str) -> Result<Lexical, Refusal>) -> Result<Lexical, Refusal> {
    let mut existing = path.to_path_buf();
    let mut rest = Vec::new();
    let mut links = 0;
    let real = loop {
        match standing(&existing) {
            Ok(real) => break real,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if fs::symlink_metadata(&existing).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
                    links += 1;
                    if links > LINKS {
                        return Err(Refusal::Unknown { what: format!("{} is a loop of links", path.display()) });
                    }
                    let target = fs::read_link(&existing).map_err(|error| io(&existing, &error))?;
                    existing = match existing.parent() {
                        Some(parent) => parent.join(target),
                        None => target,
                    };
                    continue;
                }
                let name = existing.file_name().ok_or_else(|| io(path, &error))?.to_os_string();
                rest.push(name);
                existing = existing.parent().ok_or_else(|| io(path, &error))?.to_path_buf();
            }
            Err(error) => return Err(io(&existing, &error)),
        }
    };
    let text = real
        .into_os_string()
        .into_string()
        .map_err(|_| Refusal::Unknown { what: "the folder's real path is not text".to_string() })?;
    let mut lexical = reads(&text)?;
    for name in rest.iter().rev() {
        let name = name
            .to_str()
            .ok_or_else(|| Refusal::Unknown { what: "a part of the folder's path is not text".to_string() })?;
        lexical = lexical.child(name);
    }
    Ok(lexical)
}

/// Check 5: what the folder holds. An empty folder passes; so does one that is not there.
fn inspect(dir: &Path) -> Result<(), Refusal> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io(dir, &error)),
    };
    let (mut any, mut marked) = (false, false);
    for entry in entries {
        let name = entry.map_err(|error| io(dir, &error))?.file_name().to_string_lossy().into_owned();
        if fingerprint(&name) || production_name(&name).is_some() {
            return Err(Refusal::Fingerprint { path: dir.display().to_string(), file: name });
        }
        any = true;
        marked |= name == MARKER;
    }
    if any && !marked {
        return Err(Refusal::NotOurs { path: dir.display().to_string() });
    }
    Ok(())
}

/// Check 5 again, for the folders above: a folder inside a copy of the Kotlin app's data, whatever that copy is
/// called, is inside the Kotlin app's data. Each folder above `real` is asked for the files by name.
fn above(real: &Lexical) -> Result<(), Refusal> {
    let mut folder = real.parent();
    while let Some(current) = folder {
        let dir = PathBuf::from(current.text());
        for file in ["neue.lock", "kai_master_tool.db", "neue-kai_master_tool.db"] {
            match fs::symlink_metadata(dir.join(file)) {
                Ok(_) => return Err(Refusal::Fingerprint { path: current.text(), file: file.to_string() }),
                Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {}
                Err(error) => return Err(io(&dir.join(file), &error)),
            }
        }
        folder = current.parent();
    }
    Ok(())
}

/// The Kotlin app's folders as written and as the file system resolves them: a home folder reached through a link
/// has two names, and a path is compared with both.
fn with_real(os: Os, roots: Vec<Lexical>) -> Result<Vec<Lexical>, Refusal> {
    let mut all = roots.clone();
    for root in roots {
        let real = resolved(os, Path::new(&root.text()))?;
        if !all.contains(&real) {
            all.push(real);
        }
    }
    Ok(all)
}

/// The same for a folder taken over, whose own real path is known: another folder that cannot be looked at now, as one on a share
/// that is away, stands by its written path alone, and keeps nobody from the data on this disk.
fn with_real_where_there(env: &Env, roots: Vec<Lexical>) -> Vec<Lexical> {
    let real = |root: &Lexical| {
        let path = PathBuf::from(root.text());
        if env.shares { resolved_there(env.os, &path) } else { resolved(env.os, &path) }.ok()
    };
    let real: Vec<Lexical> = roots.iter().filter_map(real).collect();
    roots.into_iter().chain(real).collect()
}

/// How deep below its top [`inspect_deep`] reads a folder, and how many entries at most.
const DEEP_LEVELS: usize = 8;
const DEEP_ENTRIES: usize = 50_000;

/// Check 5 below the top: a Kotlin lock or database anywhere in the folder means a copy of the Kotlin app's data is
/// in it (W10). Links are not followed. Past [`DEEP_ENTRIES`] entries or [`DEEP_LEVELS`] levels it stops reading; a
/// folder that large was made by the preview, which writes neither file.
fn inspect_deep(dir: &Path) -> Result<(), Refusal> {
    let mut folders = vec![(dir.to_path_buf(), 0)];
    let mut seen = 0;
    while let Some((folder, depth)) = folders.pop() {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(io(&folder, &error)),
        };
        for entry in entries {
            let entry = entry.map_err(|error| io(&folder, &error))?;
            seen += 1;
            if seen > DEEP_ENTRIES {
                return Ok(());
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if fingerprint(&name) {
                return Err(Refusal::Fingerprint { path: folder.display().to_string(), file: name });
            }
            let kind = entry.file_type().map_err(|error| io(&entry.path(), &error))?;
            if kind.is_dir() && depth < DEEP_LEVELS {
                folders.push((entry.path(), depth + 1));
            }
        }
    }
    Ok(())
}

/// A folder's device and its number there.
type Identity = (u64, u64);

/// One of the Kotlin app's folders that is there: its path, its identity, and the identities of the folders above it.
type Known = (Lexical, Identity, Vec<Identity>);

/// A folder's identity on its disk: its device and its number there. Two paths with one identity are one folder,
/// however each is reached; a bind mount is one such path no link shows (W8).
#[cfg(unix)]
fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).ok().map(|metadata| (metadata.dev(), metadata.ino()))
}

/// Windows names no identity a safe program can read yet: a mount there is seen by its link alone.
#[cfg(not(unix))]
fn identity(_: &Path) -> Option<(u64, u64)> {
    None
}

/// Whether `file`, already open, is the one `path` names now: a link put in its place as it was opened is another.
#[cfg(unix)]
fn is_the_file_at(file: &fs::File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    file.metadata().is_ok_and(|metadata| identity(path) == Some((metadata.dev(), metadata.ino())))
}

/// Windows names no identity a safe program can read yet: the path's own checks are what there is.
#[cfg(not(unix))]
fn is_the_file_at(_: &fs::File, _: &Path) -> bool {
    true
}

/// The identities of `path` and of every folder above it that is there.
fn lineage(path: &Lexical) -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    let mut current = Some(path.clone());
    while let Some(folder) = current {
        if let Some(id) = identity(Path::new(&folder.text())) {
            out.push(id);
        }
        current = folder.parent();
    }
    out
}

/// Checks 3 by identity: `path` is not one of the Kotlin app's folders reached another way, inside one, or holding
/// one. `roots` are the Kotlin folders that are there, each with its identity and the identities above it.
fn identified(path: &Lexical, roots: &[Known]) -> Result<(), Refusal> {
    let Some(mine) = identity(Path::new(&path.text())) else { return Ok(()) };
    within_none(path, roots)?;
    match roots.iter().find(|(_, _, above_root)| above_root.contains(&mine)) {
        Some((root, _, _)) => {
            Err(Refusal::ProductionRoot { path: path.text(), root: root.text(), relation: Relation::Holds })
        }
        None => Ok(()),
    }
}

/// The first half of [`identified`]: `path` is not one of the Kotlin app's folders, nor inside any of them.
fn within_none(path: &Lexical, roots: &[Known]) -> Result<(), Refusal> {
    let above_me = lineage(path);
    match roots.iter().find(|(_, id, _)| above_me.contains(id)) {
        Some((root, _, _)) => {
            Err(Refusal::ProductionRoot { path: path.text(), root: root.text(), relation: Relation::Within })
        }
        None => Ok(()),
    }
}

/// The Kotlin folders of `roots` that are there, with their identities.
fn identities(roots: &[Lexical]) -> Vec<Known> {
    roots
        .iter()
        .filter_map(|root| identity(Path::new(&root.text())).map(|id| (root.clone(), id, lineage(root))))
        .collect()
}

/// Makes `target` and the folders above it that are missing, one at a time, each checked as soon as it is there;
/// at a refusal the folders made by this call are taken away again, so nothing is left behind (W7).
fn make(os: Os, target: &Lexical, roots: &[Lexical]) -> Result<(), Refusal> {
    let mut missing = Vec::new();
    let mut current = Some(target.clone());
    while let Some(folder) = current {
        if fs::symlink_metadata(folder.text()).is_ok() {
            break;
        }
        current = folder.parent();
        missing.push(folder);
    }
    let mut made: Vec<PathBuf> = Vec::new();
    let undo = |made: &[PathBuf]| {
        for folder in made.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
    };
    for folder in missing.iter().rev() {
        let path = PathBuf::from(folder.text());
        match make_private(&path) {
            Ok(()) => made.push(path.clone()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                undo(&made);
                return Err(io(&path, &error));
            }
        }
        let checked = resolved(os, &path).and_then(|real| {
            if folder == target { allowed(&real, roots) } else { on_the_way(&real, roots) }?;
            above(&real)
        });
        if let Err(refusal) = checked {
            undo(&made);
            return Err(refusal);
        }
    }
    Ok(())
}

/// The preview's data folder: made, marked, and checked to be nobody else's.
///
/// [`DataRoot::open`] makes one from this process's environment, and nothing else does outside tests. Its files are
/// reached through it ([`DataRoot::read`], [`DataRoot::write`] and the rest), each checked again as it is used; a
/// path comes out only from [`DataRoot::file_path`], for a library that opens files itself, and is opened at once.
#[derive(Debug, Clone)]
pub struct DataRoot {
    path: PathBuf,
    real: Lexical,
    roots: Vec<Lexical>,
    identified: Vec<Known>,
    /// Whether it is the Kotlin app's folder, taken over ([`DataRoot::open_taken_at`]).
    taken: bool,
    /// Where the Kotlin APK's library lies: Android gives an app's databases a folder of their own beside its files. None where it
    /// lies in this one, as on every desk.
    library: Option<Box<DataRoot>>,
    /// What lay half written in the folders something was deleted from.
    halves: halves::Seen,
    /// Where the folder lies on a share: whether the line to it stands ([`line`]).
    line: Option<line::Line>,
    /// The files a test has refused, and how often still.
    #[cfg(feature = "testing")]
    refused: Refused,
}

/// Of each file, how often it is still to be read, and then to be refused ([`DataRoot::refuse_after`]).
#[cfg(feature = "testing")]
#[derive(Debug, Clone, Default)]
struct Refused(
    std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, (u32, u32)>>>,
    /// The places of which nothing is said for now ([`DataRoot::refuse_place`]).
    std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
);

/// A data folder of its own in the temporary folder ([`DataRoot::scratch`]), removed when dropped.
#[derive(Debug)]
pub struct Scratch {
    root: DataRoot,
    dir: PathBuf,
}

impl Scratch {
    /// The folder, through the wall's doors.
    #[must_use]
    pub fn root(&self) -> &DataRoot {
        &self.root
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The names in the folder at `path`.
fn names(path: &Path) -> Result<Vec<String>, Refusal> {
    let entries = fs::read_dir(path).map_err(|error| io(path, &error))?;
    let name = |entry: io::Result<fs::DirEntry>| {
        let entry = entry.map_err(|error| io(path, &error))?;
        entry.file_name().into_string().map_err(|_| Refusal::Unknown { what: "a name that is not text".to_string() })
    };
    entries.map(name).collect()
}

/// A file by its path from the data folder, with what its folder said of it as it was listed.
pub type Listed = (String, fs::Metadata);

/// A path the wall let through: as it is asked for, by its parts, and as it is once every link on the way is resolved.
struct Stands {
    path: PathBuf,
    lexical: Lexical,
    real: Lexical,
}

/// How a file is written: for its owner's eyes alone, and waited for until the disk has it.
#[derive(Clone, Copy)]
struct Kept {
    #[cfg_attr(not(unix), expect(dead_code, reason = "Windows keeps it by the folder, which is the person's own"))]
    private: bool,
    forced: bool,
}

/// As every file is that cannot be made again.
const FORCED: Kept = Kept { private: false, forced: true };

impl DataRoot {
    /// The data folder for this process's environment. The preview's own: decided, checked by every rule of this crate, made
    /// and marked. In the build that takes the Kotlin app's place (the `switched` feature, which the release alone is built with)
    /// it is the Kotlin app's, and no variable chooses another.
    ///
    /// # Errors
    ///
    /// The folder cannot be known, or a rule refuses it. In a test build the Kotlin app's always is.
    pub fn open() -> Result<Self, Refusal> {
        let env = Env::of_process()?;
        if cfg!(feature = "switched") { Self::open_kotlins_in(&env) } else { Self::open_in(&env) }
    }

    /// The Kotlin app's data folder for `env`, taken over (`docs/rust/R8.md`): where Kotlin decides it is, made only for somebody
    /// new, and nothing else in it touched. A folder that is away opens, and [`DataRoot::list_top`] says that it is
    /// (`neue_store::start::is_there`).
    pub(crate) fn open_kotlins_in(env: &Env) -> Result<Self, Refusal> {
        if Os::host() != Some(env.os) {
            return Err(Refusal::Unsupported);
        }
        let there = Env { shares: true, ..env.clone() };
        let folder = kotlins_folder(&there)?;
        let path = PathBuf::from(folder.text());
        if (cfg!(test) || cfg!(feature = "testing")) && !Self::scratch_folder(env.os, &resolved_there(env.os, &path)?)?
        {
            return Err(Refusal::Outside { path: folder.text() });
        }
        // What else is on a share is only looked at where the folder is on one: for any other no server is asked anything.
        make_for_somebody_new(if folder.is_on_a_share() { &there } else { env }, &folder)?;
        let real = resolved_there(env.os, &path)?;
        let on_a_share = folder.is_on_a_share() || real.is_on_a_share();
        let env = if on_a_share { &there } else { env };
        let mut others = with_real_where_there(env, production_roots(env)?);
        let mine = identity(&path);
        others.retain(|root| {
            *root != folder && *root != real && (mine.is_none() || identity(Path::new(&root.text())) != mine)
        });
        let homes = env.other_homes.iter().filter_map(|home| env.reads(home).ok()).chain([env.home()?]);
        let root = Self::taken_over(real, others, &with_real_where_there(env, homes.collect()))?;
        Ok(Self { line: on_a_share.then(line::Line::new), ..root })
    }

    /// The folder `real`, taken over, beside the Kotlin app's `others`. All of it is the app's to copy and write, so it holds neither one of
    /// those nor one of the person's `homes`, as it would where a link leads to a whole drive.
    fn taken_over(real: Lexical, others: Vec<Lexical>, homes: &[Lexical]) -> Result<Self, Refusal> {
        let path = PathBuf::from(real.text());
        if fs::metadata(&path).is_ok_and(|metadata| !metadata.is_dir()) {
            return Err(Refusal::Malformed { path: real.text(), why: "it is a file, not a folder" });
        }
        clear_of(&real, &others)?;
        let known = identities(&others);
        identified(&real, &known)?;
        let mine = identity(&path);
        let holds = |home: &Lexical| home.is_within(&real) || mine.is_some_and(|mine| lineage(home).contains(&mine));
        if real.parent().is_none() || homes.iter().any(holds) {
            return Err(Refusal::Malformed { path: real.text(), why: "it holds more than the app's own files" });
        }
        Ok(Self {
            path,
            real,
            roots: others,
            identified: known,
            taken: true,
            library: None,
            halves: halves::Seen::default(),
            line: None,
            #[cfg(feature = "testing")]
            refused: Refused::default(),
        })
    }

    /// A data folder at `dir`, a folder inside this system's temporary folder, checked by every rule against the
    /// Kotlin app's folders of this process's own environment. For other crates' tests (the `testing` feature): it
    /// refuses a folder anywhere else, so a test cannot reach a real data folder through it (W12).
    #[cfg(any(test, feature = "testing"))]
    pub fn open_at(dir: &Path) -> Result<Self, Refusal> {
        let text = dir.to_str().ok_or_else(|| Refusal::Unknown { what: "the folder is not text".to_string() })?;
        let env = Env { chosen: Var::Text(text.to_string()), ..Env::of_process()? };
        Self::open_in(&env)
    }

    /// A new, empty data folder of the preview's own inside this system's temporary folder, checked by every rule
    /// of this crate, for work that must touch nothing of the preview's own data: the copy check restores each
    /// backup into one. It is removed, with everything in it, when the [`Scratch`] is dropped.
    ///
    /// # Errors
    ///
    /// The temporary folder cannot be used, or the wall refuses the folder.
    pub fn scratch() -> Result<Scratch, Refusal> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let base = std::env::temp_dir();
        let dir = loop {
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let candidate = base.join(format!("neue-rs-scratch-{}-{n}", std::process::id()));
            match make_private(&candidate) {
                Ok(()) => break candidate,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(io(&candidate, &error)),
            }
        };
        let opened = dir
            .to_str()
            .ok_or_else(|| Refusal::Unknown { what: "the temporary folder is not text".to_string() })
            .and_then(|text| {
                let env = Env { chosen: Var::Text(text.to_string()), ..Env::of_process()? };
                if !Self::scratch_folder(env.os, &resolved(env.os, &dir)?)? {
                    return Err(Refusal::Outside { path: text.to_string() });
                }
                Self::open_in(&env)
            });
        match opened {
            Ok(root) => Ok(Scratch { root, dir }),
            Err(refusal) => {
                let _ = fs::remove_dir_all(&dir);
                Err(refusal)
            }
        }
    }

    /// Whether `real` is inside this system's temporary folder, by its real name.
    fn scratch_folder(os: Os, real: &Lexical) -> Result<bool, Refusal> {
        let temp = resolved(os, &std::env::temp_dir())?;
        Ok(real.is_within_exact(&temp) && real != &temp)
    }

    /// Decides the data folder for `env`, checks it by every rule of this crate, makes it and marks it. `env` must
    /// describe this machine: the folder is made on it. Outside this crate's own code only [`DataRoot::open`] and,
    /// for tests, [`DataRoot::open_at`] reach it.
    pub(crate) fn open_in(env: &Env) -> Result<Self, Refusal> {
        if Os::host() != Some(env.os) {
            return Err(Refusal::Unsupported);
        }
        let planned = plan(env)?;
        let roots = with_real(env.os, production_roots(env)?)?;
        Self::open_planned(env.os, &planned, roots, |_| Ok(()))
    }

    /// The preview's data folder on Android: [`FOLDER_LINUX`] inside `files`, the folder the system gave the app for
    /// its own files (`AndroidApp::internal_data_path`, `Context.getFilesDir`), checked by every rule of this crate that
    /// Android has ([`android_plan`]), made and marked.
    ///
    /// # Errors
    ///
    /// The folder is not an app's own files folder, it is named for the Kotlin app or is inside or holds the Kotlin
    /// APK's folders, it holds files that are not the preview's, or the file system will not say.
    ///
    /// In the build that takes the Kotlin app's place it is `files` itself, the Kotlin APK's, with its library in `databases`.
    #[cfg(target_os = "android")]
    pub fn open_android(files: &Path) -> Result<Self, Refusal> {
        let text =
            files.to_str().ok_or_else(|| Refusal::Unknown { what: "the app's folder is not text".to_string() })?;
        if cfg!(feature = "switched") {
            return Self::open_kotlins_apk(text);
        }
        let planned = android_plan(text)?;
        let roots = android_roots(&planned);
        Self::open_planned(Os::Linux, &planned, roots, |real| android_shape(real, 1))
    }

    /// The Kotlin APK's own data, taken over: `files` as the system names it, and the library in the folder beside it.
    #[cfg(any(test, target_os = "android"))]
    pub(crate) fn open_kotlins_apk(files: &str) -> Result<Self, Refusal> {
        let (files, databases) = android_taken(files)?;
        let open = |folder: &Lexical, name: &str| {
            let real = resolved(Os::Linux, Path::new(&folder.text()))?;
            // By its real path too it is the Kotlin APK's, and the one of its two folders it was named as.
            let own = real.parent().ok_or_else(|| Refusal::Outside { path: real.text() })?;
            android_taken(&own.child("files").text())?;
            if own.child(name) != real {
                return Err(Refusal::Outside { path: real.text() });
            }
            Self::taken_over(real, Vec::new(), &[])
        };
        let folder = open(&files, "files")?;
        let made = PathBuf::from(databases.text());
        match make_private(&made) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(io(&made, &error)),
            _ => {}
        }
        Ok(Self { library: Some(Box::new(open(&databases, "databases")?)), ..folder })
    }

    /// The checks, the making and the marking of `planned`, a folder already decided for `os`, against the Kotlin app's
    /// folders `roots`; `shape` is what the real path must be besides.
    fn open_planned(
        os: Os,
        planned: &Lexical,
        roots: Vec<Lexical>,
        shape: impl Fn(&Lexical) -> Result<(), Refusal>,
    ) -> Result<Self, Refusal> {
        let known = identities(&roots);
        let path = PathBuf::from(planned.text());

        // The same checks on the real path: a link, a junction or a mapped drive names another folder than it says.
        let real = resolved(os, &path)?;
        shape(&real)?;
        allowed(&real, &roots)?;
        above(&real)?;
        if (cfg!(test) || cfg!(feature = "testing")) && !Self::scratch_folder(os, &real)? {
            return Err(Refusal::Outside { path: real.text() });
        }
        let real_path = PathBuf::from(real.text());
        match fs::metadata(&real_path) {
            Ok(metadata) if !metadata.is_dir() => {
                return Err(Refusal::Malformed { path: real.text(), why: "it is a file, not a folder" });
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io(&real_path, &error)),
        }
        inspect(&real_path)?;
        inspect_deep(&real_path)?;
        identified_or_beside(&real, &known)?;

        // The first write, a folder at a time. Everything is then checked once more on what is really there, since
        // the checks above and the making are not one step.
        make(os, &real, &roots)?;
        let made = resolved(os, &real_path)?;
        shape(&made)?;
        allowed(&made, &roots)?;
        above(&made)?;
        identified(&made, &known)?;
        let made_path = PathBuf::from(made.text());
        inspect(&made_path)?;
        let marker = made_path.join(MARKER);
        match fs::OpenOptions::new().write(true).create_new(true).open(&marker) {
            Ok(mut file) => {
                io::Write::write_all(&mut file, MARKER_TEXT.as_bytes()).map_err(|error| io(&marker, &error))?;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(io(&marker, &error)),
        }
        close_to_others(&made_path);
        Ok(Self {
            path: made_path,
            real: made,
            roots,
            identified: known,
            taken: false,
            library: None,
            halves: halves::Seen::default(),
            line: None,
            #[cfg(feature = "testing")]
            refused: Refused::default(),
        })
    }

    /// A made-up folder of the Kotlin app's at `dir`, taken over as the switch will take the real one (`docs/rust/R8.md`):
    /// its own files keep their names. **Only in a test** (the `testing` feature), and only inside this system's temporary
    /// folder: no build that is given to anybody has this door.
    #[cfg(feature = "testing")]
    pub fn open_taken_at(dir: &Path) -> Result<Self, Refusal> {
        let env = Env::of_process()?;
        let roots = with_real(env.os, production_roots(&env)?)?;
        let real = resolved(env.os, dir)?;
        if !Self::scratch_folder(env.os, &real)?
            || roots.iter().any(|root| real.is_within(root) || root.is_within(&real))
        {
            return Err(Refusal::Outside { path: real.text() });
        }
        let known = identities(&roots);
        identified(&real, &known)?;
        Ok(Self {
            path: PathBuf::from(real.text()),
            real,
            roots,
            identified: known,
            taken: true,
            library: None,
            halves: halves::Seen::default(),
            line: None,
            #[cfg(feature = "testing")]
            refused: Refused::default(),
        })
    }

    /// [`DataRoot::open_taken_at`], as if the folder lay on a share ([`line`]): nothing is written before it is held.
    #[cfg(feature = "testing")]
    pub fn open_shared_at(dir: &Path) -> Result<Self, Refusal> {
        Ok(Self { line: Some(line::Line::new()), ..Self::open_taken_at(dir)? })
    }

    /// The folder of a trial by two computers (`tools/rewrite/two-on-a-share.py`), on a real share or on this computer's own disk, as one that has
    /// a line. **Only in a test** (the `testing` feature), only on a machine that says it was made to be thrown away, and only in a folder or a
    /// share the trial made itself, which its name says: no real data folder is reached through this.
    ///
    /// # Errors
    ///
    /// It is no such folder, or this is no such machine; or a rule of the wall refuses it.
    #[cfg(feature = "testing")]
    pub fn open_trials_at(dir: &Path) -> Result<Self, Refusal> {
        let env = Env { shares: true, ..Env::of_process()? };
        let real = resolved_there(env.os, dir)?;
        let of_a_trial = real.text().split(['\\', '/']).any(|part| part.starts_with("neue-trial-"));
        if !of_a_trial || std::env::var("NEUE_THROWAWAY").as_deref() != Ok("1") {
            return Err(Refusal::Outside { path: real.text() });
        }
        let others = with_real_where_there(&env, production_roots(&env)?);
        Ok(Self { line: Some(line::Line::new()), ..Self::taken_over(real, others, &[])? })
    }

    /// The made-up share goes away, or is back. **Only in a test** (the `testing` feature), as the two after it.
    #[cfg(feature = "testing")]
    pub fn share_goes(&self, away: bool) {
        self.line.as_ref().expect("a share").away(away);
    }

    /// Another computer holds it, or has let it go.
    #[cfg(feature = "testing")]
    pub fn share_is_anothers(&self, anothers: bool) {
        self.line.as_ref().expect("a share").is_anothers(anothers);
    }

    /// So much time goes by for the line to it.
    #[cfg(feature = "testing")]
    pub fn share_waits(&self, time: std::time::Duration) {
        self.line.as_ref().expect("a share").passes(time);
    }

    /// How often the server was asked since this was asked last.
    #[cfg(feature = "testing")]
    pub fn share_was_asked(&self) -> u32 {
        self.line.as_ref().expect("a share").asked_it()
    }

    /// The same for a made-up APK's: `dir` is what the system gives an app, with its files in `files` and its library in `databases`
    /// (`Context.getDatabasePath`), which is made where there is none.
    #[cfg(feature = "testing")]
    pub fn open_taken_apk_at(dir: &Path) -> Result<Self, Refusal> {
        let databases = dir.join("databases");
        match make_private(&databases) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(io(&databases, &error)),
            _ => {}
        }
        let library = Box::new(Self::open_taken_at(&databases)?);
        Ok(Self { library: Some(library), ..Self::open_taken_at(&dir.join("files"))? })
    }

    /// Whether this is the Kotlin app's folder, taken over, and not the preview's own.
    #[must_use]
    pub fn taken(&self) -> bool {
        self.taken
    }

    /// The folder, for this crate's tests. Code that keeps files reaches them through the methods below.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The folder as words: what to say when telling a person where the preview keeps its files.
    #[must_use]
    pub fn describe(&self) -> String {
        self.real.text()
    }

    /// A path inside the folder, for `relative`: parts separated by `/`, each a plain name by the system's own rules,
    /// none of them `.` or `..` or named for the Kotlin app, and the whole of it still inside the folder once every
    /// link on the way is resolved, a link to what is not there yet included, compared part for part in the disk's
    /// own case. Nothing on the way may be one of the Kotlin app's folders by identity (a bind mount). On Linux and
    /// the Mac a file that is there with a second name (a hard link) is refused too, since a write in place changes
    /// the other name's file; Windows gives no way to count a file's names yet.
    ///
    /// Nothing is made. The answer is about this moment: a link put in the path after it is not seen.
    fn inside(&self, relative: &str) -> Result<PathBuf, Refusal> {
        self.stands(relative).map(|at| at.path)
    }

    /// [`DataRoot::inside`], with where it stands.
    fn stands(&self, relative: &str) -> Result<Stands, Refusal> {
        if let Some(library) = self.library.as_deref().filter(|_| is_the_librarys(relative)) {
            return library.stands(relative);
        }
        #[cfg(feature = "testing")]
        if self.refused.1.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(relative) {
            return Err(Refusal::Io { path: relative.to_string(), error: "a test holds its place".to_string() });
        }
        let outside = || Refusal::Outside { path: relative.to_string() };
        if relative.is_empty() || relative.contains('\\') || relative.contains('\0') {
            return Err(outside());
        }
        let mut lexical = self.real.clone();
        let mut path = self.path.clone();
        for part in relative.split('/') {
            if part.is_empty() {
                return Err(outside());
            }
            // One part at a time through the reader, so a name the system folds or reads as a drive is refused.
            let one = self.real.again(&self.real.child(part).text()).map_err(|_| outside())?;
            if one.parts().len() != self.real.parts().len() + 1 {
                return Err(outside());
            }
            lexical = lexical.child(part);
            path.push(part);
        }
        if !self.taken {
            named(&lexical)?;
        }
        let real = resolved_by(&path, |text| self.real.again(text))?;
        if !real.is_within_exact(&self.real) || self.real.is_within_exact(&real) {
            return Err(outside());
        }
        if self.taken { clear_of(&real, &self.roots) } else { allowed(&real, &self.roots) }?;
        identified_or_above(&real, &self.identified)?;
        if one_of_several_names(&path) {
            return Err(outside());
        }
        Ok(Stands { path, lexical, real })
    }

    /// What [`DataRoot::inside`] asks of `name`, a file just listed in `folder` and seen there as `meta`, no link. Its folder was asked
    /// already, link by link and by identity, and a file adds only its own name to that: of thousands, none is resolved from the
    /// top of the disk again.
    fn holds_file(&self, folder: &Stands, name: &str, meta: &fs::Metadata, relative: &str) -> Result<(), Refusal> {
        let outside = || Refusal::Outside { path: relative.to_string() };
        if name.is_empty() || name.contains(['/', '\\', '\0']) {
            return Err(outside());
        }
        let one = self.real.again(&self.real.child(name).text()).map_err(|_| outside())?;
        if one.parts().len() != self.real.parts().len() + 1 {
            return Err(outside());
        }
        if !self.taken {
            named(&folder.lexical.child(name))?;
        }
        let real = folder.real.child(name);
        if self.taken { clear_of(&real, &self.roots) } else { allowed(&real, &self.roots) }?;
        if several_names(meta) { Err(outside()) } else { Ok(()) }
    }

    /// A file's path inside the folder, checked as [`DataRoot::inside`] checks it, for a library that opens files
    /// itself (a database). The caller opens it at once and keeps no copy of the path.
    pub fn file_path(&self, relative: &str) -> Result<PathBuf, Refusal> {
        self.inside(relative)
    }

    /// Whether nothing is at `relative`, surely. What is there and cannot be looked at now is not nothing, nor is a path the wall or the
    /// system refuses: whoever writes what it made of none would write over it (B1422). Asked before a file is taken for none, never
    /// `file_path(..)` and `exists()`, which answer no for all of these.
    #[must_use]
    pub fn is_none(&self, relative: &str) -> bool {
        let none = |error: io::Error| matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory);
        match self.inside(relative) {
            Ok(path) => fs::symlink_metadata(path).is_err_and(none),
            // Below a file there is nothing, and never will be while it stands there: held for something, whoever asks would wait for ever.
            Err(_) => relative.match_indices('/').any(|(at, _)| {
                let above = self.inside(&relative[..at]);
                above.is_ok_and(|path| fs::symlink_metadata(path).is_ok_and(|there| there.is_file()))
            }),
        }
    }

    /// The next `times` a file is read here, it is refused, as one is that another program holds; every clone of this root holds to it.
    /// **Only in a test** (the `testing` feature).
    #[cfg(feature = "testing")]
    pub fn refuse(&self, relative: &str, times: u32) {
        self.refuse_after(relative, 0, times);
    }

    /// The same once it was read `reads` times more.
    #[cfg(feature = "testing")]
    pub fn refuse_after(&self, relative: &str, reads: u32, times: u32) {
        let mut refused = self.refused.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        refused.insert(relative.to_string(), (reads, times));
    }

    /// From now on, or no more, nothing at all is said of what is at `relative`, not even whether it is there: as Windows refuses the very
    /// path of a file while another takes its place. **Only in a test** (the `testing` feature).
    #[cfg(feature = "testing")]
    pub fn refuse_place(&self, relative: &str, held: bool) {
        let mut places = self.refused.1.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if held {
            places.insert(relative.to_string())
        } else {
            places.remove(relative)
        };
    }

    #[cfg(feature = "testing")]
    fn refuses(&self, relative: &str) -> Result<(), Refusal> {
        let mut refused = self.refused.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match refused.get_mut(relative) {
            Some((0, left @ 1..)) => {
                *left -= 1;
                Err(Refusal::Io { path: relative.to_string(), error: "a test holds it".to_string() })
            }
            Some((reads @ 1.., _)) => {
                *reads -= 1;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Holds the folder for this process ([`lock`]), trying for `wait`; none while another process holds it to the end.
    ///
    /// # Errors
    ///
    /// The wall refuses the lock's file, or the system will not lock it (a folder on some shares cannot be).
    pub fn hold(&self, wait: Duration) -> Result<Option<lock::Hold>, Refusal> {
        let path = self.inside(if self.taken { lock::KOTLINS } else { lock::FILE })?;
        #[cfg(feature = "testing")]
        if self.line.as_ref().is_some_and(line::Line::has_another) {
            return Ok(None);
        }
        #[cfg(feature = "testing")]
        if self.line.as_ref().is_some_and(line::Line::is_away) {
            return Err(io(&path, &io::ErrorKind::HostUnreachable.into()));
        }
        let hold = lock::take(&path, wait).map_err(|error| io(&path, &error))?;
        if let (Some(line), Some(hold)) = (&self.line, &hold) {
            line.held(self, hold.file()).map_err(|error| io(&path, &error))?;
        }
        Ok(hold)
    }

    /// Whether the folder is on a share, where others may have it too ([`line`]).
    #[must_use]
    pub fn on_a_share(&self) -> bool {
        self.line.is_some()
    }

    /// Whether the line to a folder on a share stands, asked of the server; always, for a folder on this computer's own disk.
    ///
    /// # Errors
    ///
    /// [`Refusal::Cut`].
    pub fn line_stands(&self) -> Result<(), Refusal> {
        self.may_write(When::InPlace)
    }

    /// Whether the line to a folder on a share is known to be cut, or to be another's since: no journey is made to ask.
    #[must_use]
    pub fn line_is_cut(&self) -> bool {
        self.line.as_ref().is_some_and(line::Line::is_cut)
    }

    fn may_write(&self, when: When) -> Result<(), Refusal> {
        self.line.as_ref().map_or(Ok(()), |line| line.asked(self, when))
    }

    /// Whether another computer had the folder since this root, or the one it is a clone of, was made, or nobody has looked yet: nothing is
    /// written by it.
    #[must_use]
    pub fn another_was_here(&self) -> bool {
        self.line.as_ref().is_some_and(line::Line::is_past)
    }

    /// The same folder for whoever may look at it and change nothing: every door that writes is shut for good.
    #[must_use]
    pub fn only_read(&self) -> Self {
        Self { line: Some(line::Line::new()), ..self.clone() }
    }

    /// The folder on this computer's own disk that goes with one on a share: what is kept of it here, and what is this computer's alone. It is
    /// made where there is none.
    ///
    /// # Errors
    ///
    /// This folder is on no share; or there is no such place on this computer, as where that is on a share as well.
    pub fn on_this_computer(&self) -> Result<Self, Refusal> {
        if self.line.is_none() {
            return Err(Refusal::Unsupported);
        }
        let env = Env::of_process()?;
        // Beside the folder; a trial's computers share that, and each has a place of its own.
        #[cfg(feature = "testing")]
        let base = match std::env::var("NEUE_TRIAL_HERE") {
            Ok(here) => Lexical::read(env.os, &here)?,
            Err(_) => self.real.parent().ok_or(Refusal::Unsupported)?,
        };
        #[cfg(not(feature = "testing"))]
        let base = match env.local_appdata.text("LOCALAPPDATA")? {
            Some(local) => Lexical::read(env.os, local).map_err(|_| Refusal::Unknown {
                what: "this computer's own place for an app's files is no folder on a disk of its own".to_string(),
            })?,
            None => return Err(Refusal::Unknown { what: "LOCALAPPDATA is not set".to_string() }),
        };
        let all = base.child(KEPT_HERE);
        let folder = all.child(&print_of(&self.real));
        for folder in [&all, &folder] {
            let path = PathBuf::from(folder.text());
            match make_private(&path) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(io(&path, &error)),
                _ => {}
            }
        }
        let away = |why| match why {
            Refusal::Malformed { why: lexical::NETWORK, .. } => {
                Refusal::Unknown { what: "its place on this computer is on a network drive as well".to_string() }
            }
            why => why,
        };
        let real = resolved(env.os, &PathBuf::from(folder.text())).map_err(away)?;
        let env = Env { shares: true, ..env };
        let mut others = with_real_where_there(&env, production_roots(&env)?);
        others.push(self.real.clone());
        Self::taken_over(real, others, &[])
    }

    /// The path of a file inside the folder for who writes it by that and through no door of this, asked for once more before the file is
    /// given its name: a line that is cut gives none.
    ///
    /// # Errors
    ///
    /// As [`Self::file_path`]'s; [`Refusal::Cut`].
    pub fn file_to_write(&self, relative: &str) -> Result<PathBuf, Refusal> {
        self.may_write(When::InPlace)?;
        self.file_path(relative)
    }

    /// Where what is this computer's alone is kept: in this folder itself, but for one on a share, whose other computers would read it too
    /// ([`Self::on_this_computer`]).
    ///
    /// # Errors
    ///
    /// As [`Self::on_this_computer`]'s.
    pub fn of_this_computer(&self) -> Result<Self, Refusal> {
        if self.on_a_share() { self.on_this_computer() } else { Ok(self.clone()) }
    }

    /// The folder was held anew, and whoever has it looked and found that no other app was here meanwhile: what began before goes on writing.
    /// Until this is said it is shut out, as it is for good where [`line::OPEN`] shows that another was here.
    pub fn nobody_was_here(&self) {
        if let Some(line) = &self.line {
            line.nobody_was_here();
        }
    }

    /// The same where another app was here: what began before writes no more.
    pub fn somebody_was_here(&self) {
        if let Some(line) = &self.line {
            line.somebody_was_here();
        }
    }

    /// The same folder for what only adds to a file of its own and goes by nothing it has read, as the log does: it goes on though another
    /// computer was here.
    #[must_use]
    pub fn for_what_only_adds(&self) -> Self {
        Self { line: self.line.as_ref().map(line::Line::of_any_turn), ..self.clone() }
    }

    /// The same folder for whoever begins now, as it stands: for the window alone, once it has read anew what it had read.
    #[must_use]
    pub fn renewed(&self) -> Self {
        Self { line: self.line.as_ref().map(line::Line::renewed), ..self.clone() }
    }

    /// The files of [`line::OPEN`] are as they are by this app's own hand, which has the folder: none of them says that somebody came.
    ///
    /// # Errors
    ///
    /// The line is cut, or they cannot be listed.
    pub fn others_stand_so(&self) -> Result<(), Refusal> {
        self.may_write(When::InPlace)?;
        let Some(line) = &self.line else { return Ok(()) };
        line.others_stand_so(self).map_err(|error| io(&self.path.join(line::OPEN), &error))
    }

    /// Which file of [`line::OPEN`] is this computer's own, and so no other's.
    pub fn is_own_there(&self, name: &str) {
        if let Some(line) = &self.line {
            line.own(name);
        }
    }

    /// The bytes of a file inside the folder.
    ///
    /// Windows refuses a file for the moment in which another takes its place, though both are whole: read then, a file that is
    /// there would be none. So it is asked again for a moment (B1413). What another program holds is refused after it, as before.
    pub fn read(&self, relative: &str) -> Result<Vec<u8>, Refusal> {
        #[cfg(feature = "testing")]
        self.refuses(relative)?;
        let once = || {
            let path = self.inside(relative)?;
            fs::read(&path).map_err(|error| io(&path, &error))
        };
        read_again(once, || std::thread::sleep(Duration::from_millis(2)))
    }

    /// Writes a file inside the folder whole: to a file of its own beside it first, then put in its place, so a file
    /// is never seen half written. The folder it is in must be there ([`DataRoot::create_dir`]).
    pub fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Refusal> {
        self.write_as(relative, bytes, FORCED, || true).map(|_| ())
    }

    /// The same for what can be made again from what stands elsewhere, with the folder it is in made when it is not there: the
    /// disk is not waited for, so that hundreds of them hold up nothing else. A power cut soon after may leave the file short or
    /// empty, and whoever reads it takes that for none. In the place of a file that is there it is waited for, as any other.
    pub fn write_again(&self, relative: &str, bytes: &[u8]) -> Result<(), Refusal> {
        if self.inside(relative)?.exists() {
            return self.write(relative, bytes);
        }
        if let Some((folder, _)) = relative.rsplit_once('/') {
            self.make_dir(folder, false)?;
        }
        self.write_as(relative, bytes, Kept { private: false, forced: false }, || true).map(|_| ())
    }

    /// [`DataRoot::write`], if `stands` still says so when the new file is whole on the disk, just before it takes the other's
    /// place; whether it did. For what was worked out from the file there, which somebody else may have written meanwhile.
    pub fn write_if(&self, relative: &str, bytes: &[u8], stands: impl FnOnce() -> bool) -> Result<bool, Refusal> {
        self.write_as(relative, bytes, FORCED, stands)
    }

    /// The same for what only the person may read (`OwnerOnly`): the file is its owner's alone before the first byte goes in,
    /// where the system keeps such a thing by the file. On Windows it has the access of the person's own folder it is in.
    pub fn write_private(&self, relative: &str, bytes: &[u8]) -> Result<(), Refusal> {
        self.write_as(relative, bytes, Kept { private: true, ..FORCED }, || true).map(|_| ())
    }

    fn write_as(
        &self,
        relative: &str,
        bytes: &[u8],
        kept: Kept,
        stands: impl FnOnce() -> bool,
    ) -> Result<bool, Refusal> {
        let put = self.written_as(relative, bytes, kept, stands)?;
        if let Some(target) = put.as_ref().filter(|_| kept.forced) {
            let _ = names_settled(target);
        }
        Ok(put.is_some())
    }

    /// [`DataRoot::write_as`], its folder not yet waited for: where the file is now, if it was put there.
    fn written_as(
        &self,
        relative: &str,
        bytes: &[u8],
        kept: Kept,
        stands: impl FnOnce() -> bool,
    ) -> Result<Option<PathBuf>, Refusal> {
        self.may_write(When::Begins)?;
        let target = self.inside(relative)?;
        let temporary = self.inside(&beside(relative))?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        if kept.private {
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        }
        let make = || options.open(&temporary);
        let written = make()
            // One that is there already was left by a process that ended in a write and had this one's number.
            .or_else(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => fs::remove_file(&temporary).and_then(|()| make()),
                _ => Err(error),
            })
            .and_then(|mut file| {
                io::Write::write_all(&mut file, bytes).and_then(|()| if kept.forced { settled(&file) } else { Ok(()) })
            });
        if let Err(error) = written {
            let _ = fs::remove_file(&temporary);
            return Err(io(&temporary, &error));
        }
        Ok(self.put_at(relative, &temporary, &target, stands)?.then_some(target))
    }

    /// The file whole on the disk at `temporary` put at `target`, which was `relative`'s place as it was written, if `stands` says so;
    /// whether it was. Where it was not, it is taken away.
    fn put_at(
        &self,
        relative: &str,
        temporary: &Path,
        target: &Path,
        stands: impl FnOnce() -> bool,
    ) -> Result<bool, Refusal> {
        // Checked again just before the file takes its place.
        let away = |_: &Refusal| drop(fs::remove_file(temporary));
        if self.inside(relative).inspect_err(away)? != target {
            let _ = fs::remove_file(temporary);
            return Err(Refusal::Outside { path: relative.to_string() });
        }
        if !stands() {
            let _ = fs::remove_file(temporary);
            return Ok(false);
        }
        self.may_write(When::InPlace).inspect_err(away)?;
        in_its_place(temporary, target).map_err(|error| {
            let _ = fs::remove_file(temporary);
            Refusal::Held { path: target.display().to_string(), error: error.to_string() }
        })?;
        Ok(true)
    }

    /// Adds `bytes` to the end of a file inside the folder, made when it is not there: for a log, which gains a line at a
    /// time and is never written again whole. The path passes every check [`DataRoot::write`]'s does, and passes them once
    /// more when the file is open and before a byte goes into it, with the open file the very one the path then names where
    /// the system can tell (its device and number). The folder it is in must be there ([`DataRoot::create_dir`]).
    pub fn append(&self, relative: &str, bytes: &[u8]) -> Result<(), Refusal> {
        self.may_write(When::Begins)?;
        let target = self.inside(relative)?;
        let opened = fs::OpenOptions::new().append(true).create(true).open(&target);
        let mut file = opened.map_err(|error| io(&target, &error))?;
        if self.inside(relative)? != target || !is_the_file_at(&file, &target) {
            return Err(Refusal::Outside { path: relative.to_string() });
        }
        io::Write::write_all(&mut file, bytes).map_err(|error| io(&target, &error))
    }

    /// A file inside the folder put in another's place in one step, the other gone: what [`DataRoot::write`] ends with, for a
    /// file too long to be held whole, which was gathered beside it with [`DataRoot::append`]. Its bytes are on the disk before it has
    /// the name.
    pub fn put_in_place(&self, from: &str, to: &str) -> Result<(), Refusal> {
        let (from, to) = (self.inside(from)?, self.inside(to)?);
        let whole = fs::OpenOptions::new().write(true).open(&from).and_then(|file| settled(&file));
        whole.map_err(|error| io(&to, &error))?;
        self.may_write(When::InPlace)?;
        in_its_place(&from, &to).map_err(|error| io(&to, &error))?;
        let _ = names_settled(&to);
        Ok(())
    }

    /// [`DataRoot::append`] for a journal: a last line that a crash cut off is ended first, so that it alone is lost, and what
    /// is added is on the disk before this returns.
    pub fn append_line(&self, relative: &str, line: &[u8]) -> Result<(), Refusal> {
        self.adds_line(relative, line, true)
    }

    /// The same for a log that gains many lines, which does not wait for the disk: a last line that was cut off, by a disk that was full or
    /// a computer that lost its power, is ended first. Added to it, the next would be lost with it.
    pub fn append_entry(&self, relative: &str, line: &[u8]) -> Result<(), Refusal> {
        self.adds_line(relative, line, false)
    }

    fn adds_line(&self, relative: &str, line: &[u8], settles: bool) -> Result<(), Refusal> {
        self.may_write(When::Begins)?;
        let target = self.inside(relative)?;
        let opened = fs::OpenOptions::new().read(true).append(true).create(true).open(&target);
        let mut file = opened.map_err(|error| io(&target, &error))?;
        if self.inside(relative)? != target || !is_the_file_at(&file, &target) {
            return Err(Refusal::Outside { path: relative.to_string() });
        }
        let mut add = || {
            let mut last = *b"\n";
            if file.metadata()?.len() > 0 {
                io::Seek::seek(&mut file, io::SeekFrom::End(-1))?;
                io::Read::read_exact(&mut file, &mut last)?;
            }
            let whole = if last == *b"\n" { line.to_vec() } else { [b"\n", line].concat() };
            let new = file.metadata()?.len() == 0;
            io::Write::write_all(&mut file, &whole)?;
            if !settles {
                return Ok(());
            }
            settled(&file)?;
            if new {
                let _ = names_settled(&target);
            }
            Ok(())
        };
        add().map_err(|error| io(&target, &error))
    }

    /// A file inside the folder cut back to its first `length` bytes, never made longer: for a line that was only half
    /// written, on a disk that is full.
    pub fn cut(&self, relative: &str, length: u64) -> Result<(), Refusal> {
        self.may_write(When::InPlace)?;
        let target = self.inside(relative)?;
        let opened = fs::OpenOptions::new().write(true).open(&target);
        let file = opened.map_err(|error| io(&target, &error))?;
        if self.inside(relative)? != target || !is_the_file_at(&file, &target) {
            return Err(Refusal::Outside { path: relative.to_string() });
        }
        let cut = file.metadata().and_then(|now| if now.len() > length { file.set_len(length) } else { Ok(()) });
        cut.map_err(|error| io(&target, &error))
    }

    /// How many bytes a file inside the folder holds.
    pub fn size(&self, relative: &str) -> Result<u64, Refusal> {
        let path = self.inside(relative)?;
        fs::metadata(&path).map(|metadata| metadata.len()).map_err(|error| io(&path, &error))
    }

    /// How many bytes a file inside the folder holds, and when it was last written: whether it is the one that was read.
    pub fn stamp(&self, relative: &str) -> Result<(u64, SystemTime), Refusal> {
        let path = self.inside(relative)?;
        let stamp = fs::metadata(&path).and_then(|metadata| Ok((metadata.len(), metadata.modified()?)));
        stamp.map_err(|error| io(&path, &error))
    }

    /// Makes a folder inside the folder, and each folder on the way that is missing, every one checked as it is
    /// made.
    pub fn create_dir(&self, relative: &str) -> Result<(), Refusal> {
        self.make_dir(relative, true)
    }

    fn make_dir(&self, relative: &str, forced: bool) -> Result<(), Refusal> {
        self.may_write(When::Begins)?;
        let mut so_far = String::new();
        for part in relative.split('/') {
            if !so_far.is_empty() {
                so_far.push('/');
            }
            so_far.push_str(part);
            let path = self.inside(&so_far)?;
            match make_private(&path) {
                Ok(()) if forced => drop(names_settled(&path)),
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => {}
                Err(error) => return Err(io(&path, &error)),
            }
            self.inside(&so_far)?;
        }
        Ok(())
    }

    /// The names at the top of the folder: an error where the folder is not there, as when its drive went.
    pub fn list_top(&self) -> Result<Vec<String>, Refusal> {
        let entries = fs::read_dir(&self.path).map_err(|error| io(&self.path, &error))?;
        let mut names = entries
            .map(|entry| {
                let entry = entry.map_err(|error| io(&self.path, &error))?;
                Ok(entry.file_name().to_string_lossy().into_owned())
            })
            .collect::<Result<Vec<String>, Refusal>>()?;
        if let Some(library) = &self.library {
            names.extend(library.list_top()?.into_iter().filter(|name| is_the_librarys(name)));
        }
        Ok(names)
    }

    /// The names in a folder inside the folder, in no particular order.
    pub fn list(&self, relative: &str) -> Result<Vec<String>, Refusal> {
        names(&self.inside(relative)?)
    }

    /// The names in the folder itself, in no particular order.
    pub fn top(&self) -> Result<Vec<String>, Refusal> {
        names(&self.path)
    }

    /// Every file below a folder inside the folder, by its path from the data folder with `/` between names, in
    /// order: a name beginning with `.`, a file ending `.tmp` and a file half written by [`DataRoot::write`] are left
    /// out, as a backup leaves them, and a link is never followed. One such file of a process that ended is taken away. Nothing when the folder is not there.
    pub fn files(&self, relative: &str) -> Result<Vec<String>, Refusal> {
        self.files_and_links(relative).map(|(files, _)| files)
    }

    /// The same, with the links that were passed by: what lies behind one is not here, and is not gone either.
    pub fn files_and_links(&self, relative: &str) -> Result<(Vec<String>, Vec<String>), Refusal> {
        let (files, links) = self.files_seen(relative)?;
        Ok((files.into_iter().map(|(file, _)| file).collect(), links))
    }

    /// The same, each file with what its folder says of it as it was listed: its size and its time.
    #[allow(clippy::case_sensitive_file_extension_comparisons)] // As the Kotlin app's backup reads names: case for case.
    pub fn files_seen(&self, relative: &str) -> Result<(Vec<Listed>, Vec<String>), Refusal> {
        let (mut out, mut links) = (Vec::new(), Vec::new());
        let mut folders = vec![relative.to_string()];
        while let Some(folder) = folders.pop() {
            let at = self.stands(&folder)?;
            let path = &at.path;
            match fs::symlink_metadata(path) {
                Ok(meta) if meta.is_dir() => {}
                Ok(_) => continue,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(io(path, &error)),
            }
            for name in names(path)? {
                if let Some((_, whose)) = name.split_once(".writing-") {
                    // Half written by an app that was ended, it is nobody's; this one's own may be on its way in.
                    let ended = whose.strip_suffix(".tmp").and_then(|whose| whose.split_once('-'));
                    let own = std::process::id().to_string();
                    let number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
                    let ended = ended.is_some_and(|(pid, n)| number(pid) && number(n) && pid != own);
                    // On a share it is so only while the folder is this computer's.
                    if ended && self.may_write(When::Begins).is_ok() {
                        let _ = fs::remove_file(path.join(&name));
                    }
                    continue;
                }
                if name.starts_with('.') {
                    continue;
                }
                // Looked at as it stands in its folder, before the wall resolves it: a link is passed by, wherever
                // it points.
                let seen = path.join(&name);
                let meta = fs::symlink_metadata(&seen).map_err(|error| io(&seen, &error))?;
                let child = format!("{folder}/{name}");
                if meta.file_type().is_symlink() {
                    links.push(child);
                    continue;
                }
                if meta.is_dir() {
                    // Asked as it is looked into.
                    folders.push(child);
                    continue;
                }
                self.holds_file(&at, &name, &meta, &child)?;
                if meta.is_file() && !name.ends_with(".tmp") {
                    out.push((child, meta));
                }
            }
        }
        out.sort_by(|(a, _), (b, _)| a.cmp(b));
        links.sort();
        Ok((out, links))
    }

    /// Gives a file inside the folder another name in it, one nothing has yet: never written over.
    pub fn rename(&self, from: &str, to: &str) -> Result<(), Refusal> {
        self.may_write(When::InPlace)?;
        let (from, to) = (self.inside(from)?, self.inside(to)?);
        if fs::symlink_metadata(&to).is_ok() {
            return Err(io(&to, &io::ErrorKind::AlreadyExists.into()));
        }
        in_its_place(&from, &to).map_err(|error| io(&from, &error))?;
        let _ = names_settled(&to);
        let _ = names_settled(&from);
        Ok(())
    }

    /// Whether the file `relative` has no place here: a file stands where one of its folders would, or a folder with anything in it
    /// but empty folders has its name. A folder of nothing else is in nobody's way: with `clear` it is removed.
    pub fn no_place(&self, relative: &str, clear: bool) -> Result<bool, Refusal> {
        fn empty(folder: &Path) -> io::Result<bool> {
            for entry in fs::read_dir(folder)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() || !empty(&entry.path())? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        // From the deepest up, by the call that removes none but an empty one.
        fn removed(folder: &Path) -> io::Result<()> {
            for entry in fs::read_dir(folder)? {
                removed(&entry?.path())?;
            }
            fs::remove_dir(folder)
        }
        let mut above = String::new();
        for part in relative.split('/').rev().skip(1).collect::<Vec<_>>().into_iter().rev() {
            above = if above.is_empty() { part.to_string() } else { format!("{above}/{part}") };
            match fs::metadata(self.inside(&above)?) {
                Ok(at) if at.is_dir() => {}
                Ok(_) => return Ok(true),
                Err(_) => return Ok(false),
            }
        }
        let path = self.inside(relative)?;
        if !fs::symlink_metadata(&path).is_ok_and(|at| at.is_dir()) {
            return Ok(false);
        }
        if !empty(&path).map_err(|error| io(&path, &error))? {
            return Ok(true);
        }
        if clear {
            self.may_write(When::InPlace)?;
            removed(&path).map_err(|error| io(&path, &error))?;
            let _ = names_settled(&path);
        }
        Ok(false)
    }

    /// Removes a file inside the folder, and what an app that was ended left half written of it ([`halves`]), whether or not it is there.
    pub fn remove_file(&self, relative: &str) -> Result<(), Refusal> {
        self.may_write(When::InPlace)?;
        let path = self.inside(relative)?;
        let gone = fs::remove_file(&path);
        if gone.as_ref().err().is_none_or(|error| error.kind() == io::ErrorKind::NotFound) {
            self.halves.go_with(&path);
        }
        gone.map_err(|error| io(&path, &error))?;
        let _ = names_settled(&path);
        Ok(())
    }
}

/// The names in the folder `path` lies in waited for, where the system lets a folder be: until then a power cut may take back a name
/// that was given, or bring back one that was removed, though the file itself is on the disk. Windows has no such call for a
/// program to make, and some shares refuse it: neither is a failure.
///
/// # Errors
///
/// The disk's own refusal.
pub fn names_settled(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    if let Some(folder) = path.parent() {
        return folder_settled(folder);
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// A folder waited for, by the same rule.
///
/// # Errors
///
/// The same.
#[cfg(unix)]
pub fn folder_settled(folder: &Path) -> io::Result<()> {
    match fs::File::open(folder).and_then(|folder| settled(&folder)) {
        Err(error) if matches!(error.kind(), io::ErrorKind::InvalidInput | io::ErrorKind::Unsupported) => Ok(()),
        other => other,
    }
}

/// [`identified`] on `path`, or, when it is not there yet, on the nearest folder above it that is.
fn identified_or_above(path: &Lexical, roots: &[Known]) -> Result<(), Refusal> {
    let mut current = Some(path.clone());
    while let Some(folder) = current {
        if identity(Path::new(&folder.text())).is_some() {
            return identified(&folder, roots);
        }
        current = folder.parent();
    }
    Ok(())
}

/// [`identified`] on a data folder that is there. One that is still to be made is judged by the nearest folder above it
/// that is: that one may hold the Kotlin app's folder, as the folder of every app's data does where the two apps lie side
/// by side, but may not be inside one. What is then made is checked by itself ([`make`], and [`identified`] after it).
fn identified_or_beside(path: &Lexical, roots: &[Known]) -> Result<(), Refusal> {
    if identity(Path::new(&path.text())).is_some() {
        return identified(path, roots);
    }
    let mut above = path.parent();
    while let Some(folder) = above {
        if identity(Path::new(&folder.text())).is_some() {
            return within_none(&folder, roots);
        }
        above = folder.parent();
    }
    Ok(())
}

/// Whether `path` is a file that is there under more than one name.
fn one_of_several_names(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| several_names(&metadata))
}

/// The same of what was seen of one.
#[cfg(unix)]
fn several_names(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    metadata.is_file() && metadata.nlink() > 1
}

/// The same of what was seen of one: not known on this system.
#[cfg(not(unix))]
fn several_names(_: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests;
