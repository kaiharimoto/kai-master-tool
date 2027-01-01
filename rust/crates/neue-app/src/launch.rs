//! How this computer starts the app by itself (`DeskLaunch.jvm.kt`'s Keep Neue running, and `LoginStart` in `KeepAwake.jvm.kt`):
//! an entry of the person's own, no administrator, for an installed app alone. Every name an entry goes by is this
//! edition's (`neue_core::edition`): the preview's own, so that the app the person has keeps its own, and Kotlin's in the app that
//! takes its place (`docs/rust/R8.md`), so that what was switched on there is replaced and can be switched off.
//!
//! - **Keep Neue running** (Settings › Claude at your desk): on Windows a task every ten minutes and the same check at sign-in,
//!   on a Mac an agent. Both start nothing while the quit file (`crate::crashes`) stands.
//! - **Updating and going back**: a script beside the installers, begun as this program ends (`neue_operator`'s `versions.rs`).
//! - **Start at login** (Heavy Swarm): the Run key on Windows, an agent on a Mac, an autostart file on Linux.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use neue_core::edition::{self, Edition};
use neue_core::operator::{operator_log, unattended};
use neue_core::update::mac_install;
use neue_operator::center::ALIVE;
use neue_operator::desk::{Install, Launch};
use neue_pages::library::civil;
use neue_profile::DataRoot;

use crate::zone;

/// The stamp a version's start is told by, in the operator's folder.
pub const STARTED: &str = ALIVE;

/// `WinScripts.RUN_KEY`, as `reg` names it.
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// In the operator's folder, beside the quit file.
const KEEPER: &str = "keep-running.vbs";
const TASK_FILE: &str = "keep-running.xml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Os {
    Windows,
    Mac,
    Linux,
}

/// This one's.
const HERE: Os = if cfg!(windows) {
    Os::Windows
} else if cfg!(target_os = "macos") {
    Os::Mac
} else {
    Os::Linux
};

/// Begins the script at a path, which goes on once this program has gone.
type Begins = Box<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;
/// Runs a program of the system's: what it said, or that it could not be run or failed.
type Runs = Box<dyn Fn(&str, &[&str]) -> Result<String, String> + Send + Sync>;

/// The entries of this app.
pub struct Launches {
    os: Os,
    /// Whose entries they are.
    is: Edition,
    /// The program that runs, where its path can be written down.
    exe: Option<String>,
    /// It is one that cargo built and runs from its own folder, with what it built beside it.
    built: bool,
    /// The person's home folder; on Windows their roaming one.
    home: Option<PathBuf>,
    /// Where Linux keeps a person's settings.
    config: Option<PathBuf>,
    root: DataRoot,
    runs: Runs,
    begins: Begins,
    /// What one script at a time holds ([`WAITS`]); a test's own there.
    claim: &'static AtomicBool,
}

impl std::fmt::Debug for Launches {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Launches").finish_non_exhaustive()
    }
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // No console window of its own.
    let came = command.output().map_err(|why| format!("{program} could not be run: {why}"))?;
    let mut said = String::from_utf8_lossy(&came.stdout).into_owned();
    if came.status.success() {
        return Ok(said);
    }
    said.push_str(&String::from_utf8_lossy(&came.stderr));
    let said: String = neue_core::kotlin::trim(&said).chars().take(300).collect();
    Err(format!("{program} said: {said}"))
}

/// A script begun by the system's own shell, hearing nothing and heard by nobody, and not ended with this program.
fn begin(script: &Path) -> Result<(), String> {
    let mut command = if HERE == Os::Windows {
        let path = script.to_str().ok_or("the script's place has a name that cannot be written")?;
        let ([shell, words @ ..], folder) = unattended::windows_begins(path);
        let mut command = Command::new(shell);
        command.args(words);
        folder.map(|folder| command.current_dir(folder));
        command
    } else {
        let mut command = Command::new("/usr/bin/nohup");
        command.arg("/bin/sh").arg(script);
        command
    };
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // No console window of its own.
    command.spawn().map(|_| ()).map_err(|why| format!("the script could not be started: {why}"))
}

/// Whether a script waits for this program to go, or is about to: claimed by whoever begins one ([`Launches::hand_over`]).
static WAITS: AtomicBool = AtomicBool::new(false);

/// Why a second is not begun.
pub const UNDER_WAY: &str = "An update or a restart is already under way.";

/// Whether a script waits for this program to go, and starts the app itself when it has done its work (Kotlin's `OneHandOver`). The
/// app started again beside it would open in the middle of the installer's work.
pub fn a_script_waits() -> bool {
    WAITS.load(Ordering::SeqCst)
}

/// A folder a variable names, whole.
fn folder(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute())
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// `LocalDateTime` at `at` by this computer's clock, to the second.
fn local(at: i64) -> String {
    let seconds = (at + zone::ahead(at)).div_euclid(1_000);
    let ((year, month, day), of_day) = (civil(seconds.div_euclid(86_400)), seconds.rem_euclid(86_400));
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", of_day / 3_600, of_day / 60 % 60, of_day % 60)
}

/// `Unattended.vbsFile`: `text` as Windows' own programs read any letter, UTF-16, its mark first. UTF-8 the script host reads by the
/// computer's old code page, so that a folder with an accent in its name is another.
fn wide(text: &str) -> Vec<u8> {
    [0xff, 0xfe].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

/// `Unattended.cmdFile`: `script` for Windows' shell, its lines ended as that shell ends them.
fn cmd(script: &str) -> Vec<u8> {
    script.replace('\n', "\r\n").into_bytes()
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `exe` as an `Exec` line of Linux's holds it: quoted, what the quotes read written as itself, and no field of the line's own.
fn exec(exe: &str) -> String {
    let mut quoted = String::new();
    for c in exe.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    format!("\"{}\"", quoted.replace('\\', "\\\\").replace('%', "%%"))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let said = |why: std::io::Error| format!("{} could not be written: {why}", path.display());
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(said)?;
    }
    fs::write(path, bytes).map_err(said)
}

/// A file taken away; one that is not there is.
fn gone(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(why) if why.kind() != ErrorKind::NotFound => {
            Err(format!("{} could not be taken away: {why}", path.display()))
        }
        _ => Ok(()),
    }
}

fn there(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// A path without the mark Windows gives one it worked out itself, which its script host does not read.
fn plain(path: &str) -> String {
    let own = path.strip_prefix(r"\\?\").filter(|rest| !rest.starts_with("UNC\\"));
    own.unwrap_or(path).to_string()
}

fn own(name: &str) -> String {
    format!("{}/{name}", operator_log::FOLDER)
}

/// The program that runs, by the path it was started at. It is asked for as the app starts and kept: once a package manager has put
/// another version in its place, Linux gives the path of the file that is gone, and nothing starts by that.
pub fn program() -> Option<&'static Path> {
    static STARTED: OnceLock<Option<PathBuf>> = OnceLock::new();
    STARTED.get_or_init(|| std::env::current_exe().ok()).as_deref()
}

impl Launches {
    /// This computer's, for the app that runs, whose data is in `root`.
    pub fn new(root: DataRoot) -> Self {
        let home = folder(if HERE == Os::Windows { "APPDATA" } else { "HOME" });
        let config = folder("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|home| home.join(".config")));
        let exe = program().and_then(|exe| exe.to_str().map(str::to_string));
        // Cargo keeps what it built beside the app in `deps`, and runs a crate's tests from in there.
        let of_cargo = |own: &Path| own.ends_with("deps") || there(&own.join("deps"));
        let built = exe.as_ref().and_then(|exe| Path::new(exe).parent()).is_some_and(of_cargo);
        Launches {
            os: HERE,
            is: edition::THIS,
            exe,
            built,
            home,
            config,
            root,
            runs: Box::new(run),
            begins: Box::new(begin),
            claim: &WAITS,
        }
    }

    /// The installed program.
    fn installed(&self) -> Result<&str, String> {
        let exe = self.exe.as_deref().ok_or("The app's own program could not be found.")?;
        if self.built {
            return Err("This is not an installed build.".into());
        }
        Ok(exe)
    }

    /// A Mac's bundle, where it stays. One opened as it was downloaded runs from a place macOS made up for this once.
    fn bundle(&self) -> Result<&str, String> {
        let bundle = mac_install::bundle_of(self.installed()?).ok_or("This is not an installed build.")?;
        if bundle.contains("/AppTranslocation/") || bundle.starts_with("/Volumes/") {
            return Err("Move Neue to Applications and open it there first.".into());
        }
        // The scripts look for what runs in it by a pattern, which these are read as.
        if bundle.contains(['[', ']', '(', ')', '{', '}', '*', '+', '?', '^', '$', '|', '\\']) {
            return Err(
                "Give Neue its own name again, and its folder one of letters: this one cannot be looked for.".into()
            );
        }
        Ok(bundle)
    }

    fn home(&self) -> Result<&Path, String> {
        self.home.as_deref().ok_or_else(|| "The person's own folder could not be found.".to_string())
    }

    fn startup(&self) -> Result<PathBuf, String> {
        let folder = ["Microsoft", "Windows", "Start Menu", "Programs", "Startup"];
        Ok(folder
            .iter()
            .fold(self.home()?.to_path_buf(), |path, name| path.join(name))
            .join(format!("{}.vbs", self.is.starts.task)))
    }

    fn agent(&self, label: &str) -> Result<PathBuf, String> {
        Ok(self.home()?.join("Library").join("LaunchAgents").join(format!("{label}.plist")))
    }

    /// Where the scripts lie, and what they read and write: beside the data, or on this computer where that is on a share. `cmd.exe` stands in
    /// no folder there, and another computer's scripts are its own.
    fn here(&self) -> Result<DataRoot, String> {
        self.root.of_this_computer().map_err(|why| why.to_string())
    }

    /// The path of a file of the operator's, its folder made.
    fn path(&self, name: &str) -> Result<String, String> {
        let root = self.here()?;
        root.create_dir(operator_log::FOLDER).map_err(|why| why.to_string())?;
        let path = root.file_path(&own(name)).map_err(|why| why.to_string())?;
        path.to_str().map(plain).ok_or_else(|| "The data folder's name cannot be written down.".to_string())
    }

    /// The path of an installer, or of a script beside them, the folder made.
    fn kept(&self, name: &str) -> Result<String, String> {
        let root = self.here()?;
        root.create_dir(unattended::UPDATES).map_err(|why| why.to_string())?;
        let path = root.file_path(&format!("{}/{name}", unattended::UPDATES)).map_err(|why| why.to_string())?;
        path.to_str().map(plain).ok_or_else(|| "The data folder's name cannot be written down.".to_string())
    }

    /// `script` written beside the installers as `name` and begun: one at a time, whoever asks (`OneHandOver`). It is claimed before the
    /// file is written, since Windows reads the one that runs as it goes on, and let go of where it did not begin.
    fn hand_over(&self, name: &str, script: &[u8]) -> Result<(), String> {
        if self.claim.swap(true, Ordering::SeqCst) {
            return Err(UNDER_WAY.to_string());
        }
        let begun = self.kept(name).and_then(|path| {
            write(Path::new(&path), script)?;
            (self.begins)(Path::new(&path))
        });
        if begun.is_err() {
            self.claim.store(false, Ordering::SeqCst);
        }
        begun
    }

    /// `rollback(…)`: the version before this one put back in its place after its crashes, once this program has gone.
    ///
    /// # Errors
    ///
    /// Nothing was begun, and why.
    pub fn put_back(&self, what: &Install<'_>, why: &str) -> Result<(), String> {
        self.can_install()?;
        let (pid, log, quit) = (std::process::id().into(), self.path(unattended::LOG)?, self.path(unattended::QUIT)?);
        let (new, kept) = (self.kept(what.installer)?, self.kept(what.kept)?);
        if self.os == Os::Mac {
            let said = format!("{} {} to {}: {why}\n", unattended::ROLLED_BACK, what.version, what.from);
            self.here()?.append(&own(unattended::LOG), said.as_bytes()).map_err(|why| why.to_string())?;
            let out = self.kept("neue-update.out")?;
            let script = mac_install::script(&kept, self.bundle()?, pid, &out, None, Some(&quit));
            return self.hand_over("neue-rollback.sh", script.as_bytes());
        }
        let script = unattended::windows_rollback(&unattended::WindowsRollback {
            new_msi: &new,
            kept_msi: &kept,
            exe: self.installed()?,
            version: what.version,
            to: what.from,
            log: &log,
            pid,
            why,
            quit: &quit,
        });
        self.hand_over("neue-rollback.cmd", &cmd(&unattended::windows_opens(&script)))
    }

    /// Whether a newer version is put over this one by [`Self::update`], as far as can be told without trying.
    pub fn updates_itself(&self) -> bool {
        match self.os {
            Os::Windows => self.installed().is_ok(),
            Os::Mac => self.bundle().is_ok(),
            Os::Linux => false,
        }
    }

    /// The person's own Update: the installer at `file` put over this app once it has gone, and the app opened again. Whoever asks closes the
    /// app after it.
    ///
    /// # Errors
    ///
    /// Nothing was begun, and why.
    pub fn update(&self, file: &Path) -> Result<(), String> {
        self.can_install()?;
        let new = file.to_str().map(plain).ok_or("its place has a name that cannot be written down")?;
        let (pid, quit) = (std::process::id().into(), self.path(unattended::QUIT)?);
        if self.os == Os::Mac {
            let out = self.kept("neue-update.out")?;
            let script = mac_install::script(&new, self.bundle()?, pid, &out, None, Some(&quit));
            return self.hand_over("neue-update.sh", script.as_bytes());
        }
        let log = self.path(unattended::LOG)?;
        let script = unattended::windows_manual(&new, Some(self.installed()?), pid, &log, &quit);
        self.hand_over("neue-update.cmd", &cmd(&unattended::windows_opens(&script)))
    }

    fn windows_keeps(&self, on: bool) -> Result<(), String> {
        let startup = self.startup()?;
        if !on {
            // Whether it was there or not; what is left would only look for a script that is gone.
            let _ = (self.runs)("schtasks", &["/Delete", "/TN", self.is.starts.task, "/F"]);
            gone(&startup)?;
            for name in [TASK_FILE, KEEPER] {
                gone(Path::new(&self.path(name)?))?;
            }
            return Ok(());
        }
        let mut script = unattended::windows_keeper(self.installed()?, &self.path(unattended::QUIT)?);
        if self.root.on_a_share() {
            // A start that may have to ask is told that nobody is there.
            script = script.replace("\"\"\", 1, False", &format!("\"\" {}\", 1, False", crate::BY_ITSELF));
        }
        let (keeper, task) = (self.path(KEEPER)?, self.path(TASK_FILE)?);
        write(Path::new(&keeper), &wide(&script))?;
        write(Path::new(&task), &wide(&unattended::windows_task(&keeper, &local(now()))))?;
        (self.runs)("schtasks", &["/Create", "/TN", self.is.starts.task, "/XML", &task, "/F"])?;
        // At sign-in the same check: a task at log-on needs an administrator.
        write(&startup, &wide(&script))
    }

    fn mac_keeps(&self, on: bool) -> Result<(), String> {
        let plist = self.agent(self.is.starts.agent)?;
        let domain = format!("gui/{}", neue_core::kotlin::trim(&(self.runs)("id", &["-u"])?));
        let _ = (self.runs)("launchctl", &["bootout", &format!("{domain}/{}", self.is.starts.agent)]);
        if !on {
            return gone(&plist);
        }
        let text = unattended::mac_agent(self.bundle()?, &self.path(unattended::QUIT)?);
        write(&plist, text.replacen(unattended::AGENT, self.is.starts.agent, 1).as_bytes())?;
        let plist = plist.to_str().ok_or("The home folder's name cannot be written down.")?;
        (self.runs)("launchctl", &["bootstrap", &domain, plist]).map(|_| ())
    }

    fn starts_at_login(&self, on: bool) -> Result<(), String> {
        match self.os {
            Os::Windows if on => {
                let exe = format!("\"{}\"", self.installed()?);
                (self.runs)("reg", &["add", RUN_KEY, "/v", self.is.starts.run, "/t", "REG_SZ", "/d", &exe, "/f"])
                    .map(|_| ())
            }
            Os::Windows => {
                let _ = (self.runs)("reg", &["delete", RUN_KEY, "/v", self.is.starts.run, "/f"]);
                match (self.runs)("reg", &["query", RUN_KEY, "/v", self.is.starts.run]) {
                    Ok(_) => Err("Windows did not let go of the start entry.".into()),
                    Err(_) => Ok(()),
                }
            }
            Os::Mac if on => {
                self.bundle()?;
                let (exe, login) = (xml(self.installed()?), self.is.starts.login);
                let text = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
                     \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key>\
                     <string>{login}</string>\n<key>ProgramArguments</key><array><string>{exe}</string></array>\n\
                     <key>RunAtLoad</key><true/>\n</dict></plist>\n"
                );
                write(&self.agent(self.is.starts.login)?, text.as_bytes())
            }
            Os::Mac => gone(&self.agent(self.is.starts.login)?),
            Os::Linux => {
                let config = self.config.as_ref().ok_or("The person's own folder could not be found.")?;
                let file = config.join("autostart").join(self.is.starts.autostart);
                if !on {
                    return gone(&file);
                }
                let (exe, title) = (exec(self.installed()?), self.is.name);
                let text = format!(
                    "[Desktop Entry]\nType=Application\nName={title}\nExec={exe}\nX-GNOME-Autostart-enabled=true\n"
                );
                write(&file, text.as_bytes())
            }
        }
    }

    /// `LoginStart.set(on)`: the app started when the person signs in, or no more; why it could not be.
    pub fn login_start(&self, on: bool) -> Option<String> {
        self.starts_at_login(on).err()
    }
}

impl Launch for Launches {
    fn can_keep_running(&self) -> bool {
        match self.os {
            Os::Windows => self.installed().is_ok(),
            // One that has to be moved first is told so when it is turned on.
            Os::Mac => self.installed().is_ok_and(|exe| mac_install::bundle_of(exe).is_some()),
            Os::Linux => false,
        }
    }

    fn keep_running(&self, on: bool) -> Result<(), String> {
        match self.os {
            Os::Windows => self.windows_keeps(on),
            Os::Mac => self.mac_keeps(on),
            Os::Linux => Err("Keep Neue running is for Windows and the Mac".into()),
        }
    }

    fn extension(&self) -> &'static str {
        match self.os {
            Os::Windows => "msi",
            Os::Mac => "dmg",
            Os::Linux => "deb",
        }
    }

    fn can_install(&self) -> Result<(), String> {
        match self.os {
            Os::Windows => self.installed().map(|_| ()),
            Os::Mac => {
                let bundle = self.bundle()?;
                // The swap makes a bundle beside this one, and moves both.
                let beside = format!("{bundle}.may");
                fs::create_dir(&beside)
                    .and_then(|()| fs::remove_dir(&beside))
                    .map_err(|_| "The folder it is in cannot be written to by this user.".to_string())
            }
            Os::Linux => Err("On Linux the system installs it.".into()),
        }
    }

    fn install(&self, what: &Install<'_>) -> Result<(), String> {
        self.can_install()?;
        let (pid, log, quit) = (std::process::id().into(), self.path(unattended::LOG)?, self.path(unattended::QUIT)?);
        let (new, kept, alive) = (self.kept(what.installer)?, self.kept(what.kept)?, self.path(ALIVE)?);
        // A start on a share keeps a copy first, and may have to ask its person, before there is a server: it says that it is at work.
        let server = what.server && !self.root.on_a_share();
        if self.os == Os::Mac {
            let check = mac_install::Check {
                alive,
                version: what.version.into(),
                from: what.from.into(),
                report: log,
                seconds: unattended::alive_seconds(server),
                server,
            };
            let out = self.kept("neue-update.out")?;
            let script = mac_install::script(&new, self.bundle()?, pid, &out, Some(&check), Some(&quit));
            return self.hand_over("neue-update.sh", script.as_bytes());
        }
        let script = unattended::windows_owing(&unattended::WindowsUpdate {
            new_msi: &new,
            kept_msi: Some(&kept),
            exe: self.installed()?,
            alive: &alive,
            version: what.version,
            from: what.from,
            log: &log,
            pid,
            quit: &quit,
            server,
        });
        self.hand_over("neue-update.cmd", &cmd(&unattended::windows_opens(&script)))
    }

    fn end(&self) {
        crate::ends::now(0)
    }

    fn keep_running_left(&self) -> bool {
        let files = match self.os {
            Os::Windows => {
                let keeper = self.here().and_then(|root| root.file_path(&own(KEEPER)).map_err(|why| why.to_string()));
                vec![self.startup(), keeper]
            }
            Os::Mac => vec![self.agent(self.is.starts.agent)],
            Os::Linux => Vec::new(),
        };
        files.iter().flatten().any(|path| there(path))
    }
}

#[cfg(test)]
mod tests;
