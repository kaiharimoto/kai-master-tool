//! Where the Rust preview keeps its files, and the wall between that and the Kotlin app's data.
//!
//! The Kotlin app ships, and its data folder is a person's decks, guides, keys and sync identity. Until the Rust
//! app reads all of it, it must never write a byte there (`docs/perf/RUST-PLAN.md` §1). This crate is that rule as
//! code. Every file the preview touches is reached through a [`DataRoot`], and a `DataRoot` can only be made by
//! [`DataRoot::open`], which refuses any folder that is, is inside, or holds a folder the Kotlin app uses.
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
//!    computes them from the same variables ([`production_roots`]): the preview may not be one, be inside one, or
//!    hold one.
//! 4. **The real folder.** The path with every link resolved is put through 2 and 3 again.
//! 5. **What is in it.** A folder that holds files and not the preview's own marker is not the preview's, whatever
//!    it is called; and a folder that holds the Kotlin app's lock or database is the Kotlin app's, marker or not.
//!
//! Everything fails closed: when the home folder is unknown, a variable is not text, or the file system will not
//! say, the answer is a refusal.
//!
//! There is no network in this crate or in any crate of the workspace before the stage that builds sync:
//! `cargo xtask deps` refuses a network package in the dependency graph, and `clippy.toml` refuses `std::net`.
//! "Cloud writes disabled" is a property of the build, not a setting.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub mod lexical;

use lexical::{Lexical, fold};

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
        })
    }

    fn home(&self) -> Result<Lexical, Refusal> {
        let name = if self.os == Os::Windows { "USERPROFILE" } else { "HOME" };
        let text = self
            .home
            .text(name)?
            .ok_or_else(|| Refusal::Unknown { what: format!("{name} is not set, so the home folder is unknown") })?;
        Lexical::read(self.os, text)
            .map_err(|_| Refusal::Unknown { what: format!("{name} is not an absolute folder: {text:?}") })
    }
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
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(f, "the Rust preview keeps no files on this system yet"),
            Self::Unknown { what } => write!(f, "the preview's data folder cannot be decided: {what}"),
            Self::Malformed { path, why } => write!(f, "{path:?} cannot be the preview's data folder: {why}"),
            Self::ProductionName { path, part } => {
                write!(
                    f,
                    "{path:?} cannot be the preview's data folder: {part:?} is named for the Kotlin app, whose files the preview never touches"
                )
            }
            Self::ProductionRoot { path, root, relation: Relation::Within } => {
                write!(f, "{path:?} cannot be the preview's data folder: it is in {root:?}, which the Kotlin app uses")
            }
            Self::ProductionRoot { path, root, relation: Relation::Holds } => {
                write!(f, "{path:?} cannot be the preview's data folder: it holds {root:?}, which the Kotlin app uses")
            }
            Self::Fingerprint { path, file } => {
                write!(
                    f,
                    "{path:?} cannot be the preview's data folder: it holds {file:?}, which the Kotlin app writes"
                )
            }
            Self::NotOurs { path } => {
                write!(
                    f,
                    "{path:?} cannot be the preview's data folder: it holds files and no {MARKER}, so it is somebody else's"
                )
            }
            Self::Outside { path } => write!(f, "{path:?} would leave the preview's data folder"),
            Self::Io { path, error } => write!(f, "the preview's data folder {path:?} cannot be used: {error}"),
        }
    }
}

impl std::error::Error for Refusal {}

/// The name of the Kotlin app this part carries, when it carries one.
///
/// Matched anywhere in the part and without regard to case, so a renamed copy (`NeueMasterTool-backup`) is still
/// somebody's data: the app's folder on each system, its Android and Mac identifiers, and the studio's store.
#[must_use]
pub fn production_name(part: &str) -> Option<&'static str> {
    const NAMES: [&str; 4] = ["neuemastertool", "neue-master-tool", "com.kaiharimoto.", "mastertool-studio"];
    let folded = fold(part);
    NAMES.into_iter().find(|name| folded.contains(name))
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
    Lexical::read(env.os, &absolute)
        .map_err(|_| unknown(format!("{name} is {parent:?}, which does not name a folder that can be compared")))
}

/// Every folder the Kotlin app, its installer and its tools write as their own, for this environment.
///
/// The data folder is computed exactly as `Platform.dataDir` computes it, and also from the home folder, since the
/// JVM's own idea of home (`user.home`) need not be the variable's. Beside it: where the installer puts the program,
/// the folders the app registers itself to start from, and the studio's store.
pub fn production_roots(env: &Env) -> Result<Vec<Lexical>, Refusal> {
    let home = env.home()?;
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

fn io(path: &Path, error: &io::Error) -> Refusal {
    Refusal::Io { path: path.display().to_string(), error: error.to_string() }
}

/// How many links whose targets are missing [`resolved`] follows before it calls them a loop, as the systems do.
const LINKS: usize = 40;

/// The path with every link resolved: the deepest part of it that exists is resolved by the file system, and the
/// parts that do not exist yet are added to that.
///
/// A link whose target is missing is there, and is not a name that does not exist yet: a file made through it is
/// made at its target. So it is read as its target, and that is resolved in turn.
fn resolved(os: Os, path: &Path) -> Result<Lexical, Refusal> {
    let mut existing = path.to_path_buf();
    let mut rest = Vec::new();
    let mut links = 0;
    let real = loop {
        match fs::canonicalize(&existing) {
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
    let mut lexical = Lexical::read(os, &text)?;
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

/// The preview's data folder: made, marked, and checked to be nobody else's.
///
/// There is no other way to make one than [`DataRoot::open`], and no way to get a path out of one that leaves it.
/// Code that keeps files takes a `&DataRoot`, never a path of its own making.
#[derive(Debug)]
pub struct DataRoot {
    path: PathBuf,
    real: Lexical,
    roots: Vec<Lexical>,
}

impl DataRoot {
    /// Decides the preview's data folder for `env`, checks it by every rule of this crate, makes it and marks it.
    ///
    /// `env` must describe this machine: the folder is made on it.
    pub fn open(env: &Env) -> Result<Self, Refusal> {
        if Os::host() != Some(env.os) {
            return Err(Refusal::Unsupported);
        }
        let planned = plan(env)?;
        let roots = with_real(env.os, production_roots(env)?)?;
        let path = PathBuf::from(planned.text());

        // The same checks on the real path: a link, a junction or a mapped drive names another folder than it says.
        let real = resolved(env.os, &path)?;
        allowed(&real, &roots)?;
        above(&real)?;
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

        // The first write. Everything is then checked once more on what is really there, since the checks above
        // and the making are not one step.
        fs::create_dir_all(&real_path).map_err(|error| io(&real_path, &error))?;
        let made = resolved(env.os, &real_path)?;
        allowed(&made, &roots)?;
        above(&made)?;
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
        Ok(Self { path: made_path, real: made, roots })
    }

    /// The folder.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A path inside the folder, for `relative`: parts separated by `/`, each a plain name by the system's own rules,
    /// none of them `.` or `..` or named for the Kotlin app, and the whole of it still inside the folder once every
    /// link on the way is resolved, a link to what is not there yet included. On Linux and the Mac a file that is
    /// there with a second name (a hard link) is refused too, since a write in place changes the other name's file;
    /// Windows gives no way to count a file's names yet.
    ///
    /// Nothing is made. A file is opened at the path this returns, and nowhere else. The answer is about this moment:
    /// a link put in the path after it is not seen (`docs/rust/R0.md`).
    pub fn inside(&self, relative: &str) -> Result<PathBuf, Refusal> {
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
            let one = Lexical::read(self.real.os(), &self.real.child(part).text()).map_err(|_| outside())?;
            if one.parts().len() != self.real.parts().len() + 1 {
                return Err(outside());
            }
            lexical = lexical.child(part);
            path.push(part);
        }
        named(&lexical)?;
        let real = resolved(self.real.os(), &path)?;
        if !real.is_within(&self.real) || self.real.is_within(&real) {
            return Err(outside());
        }
        allowed(&real, &self.roots)?;
        if one_of_several_names(&path) {
            return Err(outside());
        }
        Ok(path)
    }
}

/// Whether `path` is a file that is there under more than one name.
#[cfg(unix)]
fn one_of_several_names(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.nlink() > 1)
}

/// Whether `path` is a file that is there under more than one name: not known on this system.
#[cfg(not(unix))]
fn one_of_several_names(_: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests;
