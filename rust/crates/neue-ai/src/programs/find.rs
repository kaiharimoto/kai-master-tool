//! `AiDesk.which` and `loginPath`: where a command-line app is, on the PATH a terminal would have.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use neue_core::kotlin;
use neue_net::live::Stop;

use super::Launch;

/// `AiDesk.env(name)`: a variable of the environment, where a key may be already.
#[must_use]
pub fn env(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !kotlin::is_blank(v))
}

/// How long the login shell has to say its PATH.
const SHELL: Duration = Duration::from_secs(5);
/// What stands before it, among whatever else a person's own files print.
const MARK: &str = "__PATH__";

/// The login shell's PATH: asked for once a launch, by whoever needs it first.
#[derive(Default)]
struct Login {
    asked: bool,
    path: Option<&'static OsStr>,
    waiting: Vec<SyncSender<()>>,
}

/// `loginPath`: an app opened from the Finder or a desktop's menu is handed a bare PATH, without the folders Homebrew, npm
/// and nvm install into, so it is read once from the login shell, as editors do. A shell that never answers is ended, where
/// Kotlin waits for it for ever; and whoever is stopped meanwhile is answered none, while the shell goes on for the next.
#[must_use]
pub fn login_path(stop: &Stop) -> Option<&'static OsStr> {
    static LOGIN: LazyLock<Mutex<Login>> = LazyLock::new(Mutex::default);
    let held = || LOGIN.lock().unwrap_or_else(PoisonError::into_inner);
    let (told, tell) = sync_channel(2);
    let first = {
        let mut login = held();
        if login.path.is_some() {
            return login.path;
        }
        login.waiting.push(told.clone());
        !std::mem::replace(&mut login.asked, true)
    };
    let _also = stop.also(move || {
        let _ = told.try_send(());
    });
    if first {
        let ask = move || {
            let found = asked_here();
            let mut login = held();
            login.path = Some(Box::leak(found.into_boxed_os_str()));
            for waits in login.waiting.drain(..) {
                let _ = waits.try_send(());
            }
        };
        if super::named("the login shell's PATH", ask).is_err() {
            held().path = Some(Box::leak(env::var_os("PATH").unwrap_or_default().into_boxed_os_str()));
        }
    }
    loop {
        if let Some(path) = held().path {
            return Some(path);
        }
        if stop.stopped() || tell.recv().is_err() {
            return None;
        }
    }
}

fn asked_here() -> OsString {
    let own = env::var_os("PATH").unwrap_or_default();
    if cfg!(windows) || !super::CAN_RUN {
        return own;
    }
    let shell = env::var("SHELL").ok().filter(|s| runs(Path::new(s)));
    let said = asked(shell.as_deref().unwrap_or("/bin/bash"), &own);
    joined(said.as_deref().map(OsStr::new).into_iter().chain([own.as_os_str()]))
}

/// What `shell` says its PATH is, with `own` to begin from.
fn asked(shell: &str, own: &OsStr) -> Option<String> {
    let args = [shell, "-ilc", "echo __PATH__$PATH"].map(ToString::to_string).to_vec();
    let launch = Launch { args, ..Launch::default() };
    let ran = super::run_with(&launch, own, SHELL, &Stop::new());
    said(&ran.out).or_else(|| said(&ran.err))
}

/// The PATH in what a login shell printed. One shell (fish) keeps it as a list, and says the mark again before each folder.
fn said(out: &str) -> Option<String> {
    let line = kotlin::lines(out).into_iter().find_map(|line| line.strip_prefix(MARK))?;
    Some(kotlin::trim(line).replace(&format!(" {MARK}"), ":"))
}

/// Several PATHs as one, each folder once and none empty.
fn joined<'a>(paths: impl IntoIterator<Item = &'a OsStr>) -> OsString {
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in paths.into_iter().flat_map(env::split_paths) {
        if !folder.as_os_str().is_empty() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    env::join_paths(folders).unwrap_or_default()
}

/// The PATH a program is given: its own folder, then `path`.
pub(super) fn path_with(beside: Option<&Path>, path: &OsStr) -> OsString {
    let Some(beside) = beside.and_then(|b| std::path::absolute(b).ok()) else { return path.to_os_string() };
    let folders = std::iter::once(beside).chain(env::split_paths(path));
    env::join_paths(folders).unwrap_or_else(|_| path.to_os_string())
}

/// Whether the file at `path` is one that can be run.
#[must_use]
pub fn runs(path: &Path) -> bool {
    #[cfg(all(unix, not(target_os = "android")))]
    let may = rustix::fs::access(path, rustix::fs::Access::EXEC_OK).is_ok();
    #[cfg(not(all(unix, not(target_os = "android"))))]
    let may = super::CAN_RUN;
    may && path.is_file()
}

/// What this computer says of where its programs are.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// The PATH a terminal would have.
    pub path: OsString,
    /// The person's own folder.
    pub home: PathBuf,
    /// Windows' `APPDATA`.
    pub app_data: Option<PathBuf>,
    /// Windows' `LOCALAPPDATA`.
    pub local_app_data: Option<PathBuf>,
}

impl Places {
    /// This computer's own; without a PATH when it was stopped.
    #[must_use]
    pub fn here(stop: &Stop) -> Self {
        let folder = |name| env::var_os(name).map(PathBuf::from).filter(|_| cfg!(windows));
        Self {
            path: login_path(stop).unwrap_or_default().to_os_string(),
            home: env::home_dir().unwrap_or_default(),
            app_data: folder("APPDATA"),
            local_app_data: folder("LOCALAPPDATA"),
        }
    }

    /// `which(program, hint)`: `hint` when it runs, else the first of `program` on the PATH, else where the installers put
    /// it. A folder is no program, where Kotlin takes a hint that is one.
    #[must_use]
    pub fn find(&self, program: &str, hint: Option<&str>) -> Option<PathBuf> {
        if let Some(hint) = hint.map(Path::new).filter(|hint| runs(hint)) {
            return Some(hint.to_path_buf());
        }
        let folders = env::split_paths(&self.path).chain(self.usual());
        folders.filter(|f| !f.as_os_str().is_empty()).find_map(|folder| {
            let found = named(program).into_iter().map(|name| folder.join(name)).find(|file| runs(file))?;
            Some(std::path::absolute(&found).unwrap_or(found))
        })
    }

    /// `usualFolders()`: where the installers put them, when the PATH does not say.
    fn usual(&self) -> Vec<PathBuf> {
        let own = [".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", ".volta/bin"];
        let mut all: Vec<PathBuf> = own.iter().map(|at| self.home.join(at)).collect();
        all.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
        all.extend(self.app_data.as_ref().map(|at| at.join("npm")));
        for at in ["Programs/claude", "Microsoft/WinGet/Links"] {
            all.extend(self.local_app_data.as_ref().map(|local| local.join(at)));
        }
        let mut node: Vec<PathBuf> = std::fs::read_dir(self.home.join(".nvm/versions/node"))
            .map(|all| all.flatten().map(|one| one.path()).collect())
            .unwrap_or_default();
        node.sort();
        all.extend(node.into_iter().rev().map(|one| one.join("bin")));
        all
    }
}

/// `candidates(program)`: the names it may have. npm installs a `.cmd` on Windows, with a shell's script of the bare name
/// beside it.
fn named(program: &str) -> Vec<String> {
    if cfg!(windows) {
        ["exe", "cmd", "bat"].iter().map(|e| format!("{program}.{e}")).chain([program.to_string()]).collect()
    } else {
        vec![program.to_string()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shells_path_is_found_among_whatever_else_it_prints() {
        assert_eq!(said("Welcome\r\nx __PATH__/no\n__PATH__/a:/b \n__PATH__/c\n").as_deref(), Some("/a:/b"));
        assert_eq!(said("no path here"), None);
        assert_eq!(
            said("__PATH__/a b __PATH__/c __PATH__/d\n").as_deref(),
            Some("/a b:/c:/d"),
            "a shell that keeps a list"
        );
    }

    #[cfg(unix)]
    #[test]
    fn each_folder_stands_once_and_the_shells_come_first() {
        let all = joined([OsStr::new("/a:/b::/a"), OsStr::new("/b:/c:")]);
        assert_eq!(all, "/a:/b:/c");
        assert_eq!(path_with(Some(Path::new("/z")), &all), "/z:/a:/b:/c");
        assert_eq!(path_with(None, &all), all);
    }

    /// Whatever the shell does, it is answered in time: Kotlin waits for one that never ends.
    #[cfg(all(unix, not(target_os = "android")))]
    #[test]
    fn a_login_shell_is_asked_and_one_that_is_none_says_nothing() {
        assert!(asked("/bin/bash", OsStr::new("/made-up/bin:/usr/bin")).is_some_and(|p| p.contains('/')));
        assert_eq!(asked("/no/such/shell", OsStr::new("/usr/bin")), None);
    }
}
