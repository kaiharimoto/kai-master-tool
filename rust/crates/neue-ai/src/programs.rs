//! Where a coding plan's command-line app is, and how one is begun (`AiDesk`'s `which`, `loginPath` and `openTerminal`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use neue_core::kotlin;

/// How long the login shell may take to say its `PATH`.
const SHELL: Duration = Duration::from_secs(5);
/// What the login shell's answer is known by, among whatever else a person's own files print.
const MARK: &str = "__PATH__";

/// Which system this is, where they differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Windows.
    Windows,
    /// macOS.
    Mac,
    /// Linux.
    Linux,
}

impl System {
    /// The one this runs on.
    #[must_use]
    pub fn here() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Linux
        }
    }
}

/// What of the person's environment says where programs are.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// `PATH`, as the app was given it.
    pub path: String,
    /// The home folder.
    pub home: String,
    /// `SHELL`.
    pub shell: Option<String>,
    /// `APPDATA`.
    pub app_data: Option<String>,
    /// `LOCALAPPDATA`.
    pub local_app_data: Option<String>,
}

impl Places {
    /// This process's own.
    #[must_use]
    pub fn here() -> Self {
        let of = |name: &str| std::env::var(name).ok();
        Self {
            path: of("PATH").unwrap_or_default(),
            home: of(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default(),
            shell: of("SHELL"),
            app_data: of("APPDATA"),
            local_app_data: of("LOCALAPPDATA"),
        }
    }
}

/// Where the command-line apps are looked for.
#[derive(Debug)]
pub struct Programs {
    system: System,
    places: Places,
    path: OnceLock<String>,
}

impl Programs {
    /// Looked for on `system`, from `places`.
    #[must_use]
    pub fn new(system: System, places: Places) -> Self {
        Self { system, places, path: OnceLock::new() }
    }

    fn between(&self) -> char {
        if self.system == System::Windows { ';' } else { ':' }
    }

    /// `loginPath`: the `PATH` a terminal would have. An app opened from a menu is handed a bare one, without the folders
    /// the command-line apps and what they run on live in, so it is read once from the login shell.
    pub fn path(&self) -> &str {
        self.path.get_or_init(|| {
            let own = self.places.path.clone();
            if self.system == System::Windows {
                return own;
            }
            let shell = self.places.shell.as_deref().filter(|shell| runs(Path::new(shell))).unwrap_or("/bin/bash");
            let said = shell_said(shell);
            let mut seen = HashSet::new();
            let both = said.iter().flat_map(|said| said.split(':')).chain(own.split(':'));
            both.filter(|folder| !kotlin::is_blank(folder) && seen.insert(*folder)).collect::<Vec<_>>().join(":")
        })
    }

    /// `usualFolders()`: where the installers put them, when the `PATH` does not say.
    #[must_use]
    pub fn usual(&self) -> Vec<String> {
        let home = &self.places.home;
        let mut out: Vec<String> = ["/.local/bin", "/.claude/local", "/.npm-global/bin", "/.bun/bin", "/.volta/bin"]
            .iter()
            .map(|under| format!("{home}{under}"))
            .collect();
        out.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(str::to_string));
        if self.system == System::Windows {
            out.extend(self.places.app_data.iter().map(|at| format!("{at}\\npm")));
            if let Some(at) = &self.places.local_app_data {
                out.push(format!("{at}\\Programs\\claude"));
                out.push(format!("{at}\\Microsoft\\WinGet\\Links"));
            }
            out.push(format!("{home}\\.local\\bin"));
        }
        let versions = std::fs::read_dir(format!("{home}/.nvm/versions/node"));
        let mut nodes: Vec<PathBuf> = versions.into_iter().flatten().flatten().map(|e| e.path()).collect();
        nodes.sort_by_key(|node| std::cmp::Reverse(node.to_string_lossy().into_owned()));
        out.extend(nodes.iter().map(|node| format!("{}/bin", node.display())));
        out
    }

    /// `which(program, hint)`: where `program` is: `hint` when that runs, else by the `PATH`, else in the usual folders.
    #[must_use]
    pub fn which(&self, program: &str, hint: Option<&str>) -> Option<String> {
        if let Some(hint) = hint.filter(|hint| runs(Path::new(hint))) {
            return Some(hint.to_string());
        }
        let names = if self.system == System::Windows {
            vec![format!("{program}.exe"), format!("{program}.cmd"), format!("{program}.bat"), program.to_string()]
        } else {
            vec![program.to_string()]
        };
        let usual = self.usual();
        let folders = self.path().split(self.between()).chain(usual.iter().map(String::as_str));
        let mut seen = HashSet::new();
        for folder in folders.filter(|folder| !folder.is_empty() && seen.insert(*folder)) {
            for name in &names {
                let at = Path::new(folder).join(name);
                if at.is_file() && runs(&at) {
                    return std::path::absolute(&at).ok().map(|at| at.to_string_lossy().into_owned());
                }
            }
        }
        None
    }

    /// `builder(args, …)`'s environment: the program's own folder before the `PATH`, so that a `node` beside one of npm's is
    /// found; then whatever the launch adds.
    #[must_use]
    pub fn environment(&self, program: &str, added: &[(String, String)]) -> Vec<(String, String)> {
        let own = Path::new(program).parent().filter(|folder| !folder.as_os_str().is_empty());
        let own = own.and_then(|folder| std::path::absolute(folder).ok()).map(|folder| folder.display().to_string());
        let path: Vec<&str> = own.as_deref().into_iter().chain([self.path()]).collect();
        let path = path.join(&self.between().to_string());
        std::iter::once(("PATH".to_string(), path)).chain(added.iter().cloned()).collect()
    }

    /// `openTerminal(command)`: a terminal's window with `command` running in it, for a sign-in that wants a person at the
    /// keyboard. The window is the person's: nothing here ends it. Whether one was opened.
    #[must_use]
    pub fn open_terminal(&self, command: &str) -> bool {
        self.terminals(command).iter().any(|args| {
            let mut ask = Command::new(&args[0]);
            // As the system's own tool is asked: what follows is one line, already as `cmd` reads it.
            #[cfg(windows)]
            std::os::windows::process::CommandExt::raw_arg(&mut ask, args[1..].join(" "));
            #[cfg(not(windows))]
            ask.args(&args[1..]);
            let opened = ask.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            let Ok(mut opened) = opened else { return false };
            // Waited for apart, so that nothing is left of it when the person shuts it.
            drop(thread::Builder::new().name("neue-terminal".into()).spawn(move || opened.wait()));
            true
        })
    }

    /// Each way to open one here, the first tried first.
    #[must_use]
    pub fn terminals(&self, command: &str) -> Vec<Vec<String>> {
        let all = |args: &[&str]| args.iter().map(ToString::to_string).collect::<Vec<_>>();
        match self.system {
            System::Windows => vec![all(&["cmd", "/c", "start", "\"Neue Master Tool\"", "cmd", "/k", command])],
            System::Mac => {
                let escaped = command.replace('\\', "\\\\").replace('"', "\\\"");
                let script = format!("tell application \"Terminal\" to do script \"{escaped}\"");
                vec![all(&["osascript", "-e", &script, "-e", "tell application \"Terminal\" to activate"])]
            }
            System::Linux => {
                let script = format!("{command}; exec \"${{SHELL:-bash}}\"");
                [
                    &["x-terminal-emulator", "-e"][..],
                    &["gnome-terminal", "--"],
                    &["konsole", "-e"],
                    &["xfce4-terminal", "-x"],
                    &["kitty"],
                    &["alacritty", "-e"],
                    &["xterm", "-e"],
                ]
                .iter()
                .map(|terminal| all(&[terminal, &["bash", "-lc", &script][..]].concat()))
                .collect()
            }
        }
    }
}

/// `File.canExecute()`.
fn runs(at: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(at).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    at.exists()
}

/// What the login shell says its `PATH` is, none when it takes too long or says nothing. It is no program of a run's, and it
/// is not put in a group of its own: an interactive shell in one stops at the first word to its terminal.
fn shell_said(shell: &str) -> Option<String> {
    let mut asked = Command::new(shell)
        .args(["-ilc", &format!("echo {MARK}$PATH")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let output = asked.stdout.take();
    let (tell, said) = channel();
    let reading = thread::Builder::new().name("neue-login-path".into()).spawn(move || {
        if let Some(mut output) = output {
            let _ = neue_net::live::lines(&mut output, (1 << 20, 1 << 24), &mut |line| match line.strip_prefix(MARK) {
                Some(path) => {
                    let _ = tell.send(kotlin::trim(path).to_string());
                    false
                }
                None => true,
            });
        }
    });
    let path = said.recv_timeout(SHELL).ok();
    let _ = asked.kill();
    let _ = asked.wait();
    drop(reading);
    path
}
