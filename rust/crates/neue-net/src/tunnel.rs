//! Cloudflare's tunnel, shared by the doors of this computer (`TunnelHolder.kt`, `LoungeDoor.jvm.kt`): one `cloudflared`
//! runs while **any** door wants it. A door that lets go never cuts the others: the program stops when the last one has gone.
//! Cloudflare routes each address to its own port; the program is one, and this computer opens nothing itself.
//!
//! The token travels in the program's environment, never on a command line another program could read, and is in no error.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::kotlin;
use neue_core::operator::tunnel_health::{self, REGISTERED};

/// The Lounge's name among the doors.
pub const LOUNGE: &str = "lounge";
/// The operator's.
pub const OPERATOR: &str = "operator";

/// What a door hears of the program: a line it logged.
pub type Line = Arc<dyn Fn(&str) + Send + Sync>;
/// And its end, with the code it left.
pub type Ended = Arc<dyn Fn(i32) + Send + Sync>;
/// What stops a program that runs.
pub type Stop = Box<dyn FnOnce() + Send>;
/// How the program is run with a token: what stops it, or why it does not run.
pub type Start = Box<dyn Fn(&str, Line, Ended) -> Result<Stop, String> + Send + Sync>;

/// The longest line of the program's that is read; the rest of it is passed over.
const LONGEST: u64 = 8 * 1024;

struct Listener {
    who: String,
    line: Line,
    ended: Ended,
}

#[derive(Default)]
struct State {
    listeners: Vec<Listener>,
    running: Option<Stop>,
    /// Which program is the current one: an old one's end, heard late, is not this one's.
    generation: u64,
    /// The connections up now, each with the line it was said by.
    links: BTreeSet<i32>,
    registered: BTreeMap<i32, String>,
}

impl State {
    /// Whatever runs let go of; its stop, to be made outside the lock.
    fn put_down(&mut self) -> Option<Stop> {
        self.links.clear();
        self.registered.clear();
        self.generation += 1;
        self.running.take()
    }
}

struct Inner {
    start: Start,
    token: Box<dyn Fn() -> Option<String> + Send + Sync>,
    state: Mutex<State>,
}

/// `TunnelHolder`.
#[derive(Clone)]
pub struct Tunnel(Arc<Inner>);

impl Drop for Inner {
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(PoisonError::into_inner);
        if let Some(stop) = state.put_down() {
            stop();
        }
    }
}

impl Tunnel {
    /// The tunnel run by `start` with the token `token` gives, read each time it starts.
    pub fn new(start: Start, token: Box<dyn Fn() -> Option<String> + Send + Sync>) -> Self {
        Tunnel(Arc::new(Inner { start, token, state: Mutex::default() }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Who wants it now.
    #[must_use]
    pub fn wanting(&self) -> Vec<String> {
        self.state().listeners.iter().map(|l| l.who.clone()).collect()
    }

    /// Whether the program runs.
    #[must_use]
    pub fn runs(&self) -> bool {
        self.state().running.is_some()
    }

    /// `want(who, line, ended)`: started if it does not run, else joined, and told what is up already.
    ///
    /// # Errors
    ///
    /// Why it does not run, in words. The door is heard of all the same: starting again starts it for every door.
    pub fn want(&self, who: &str, line: &Line, ended: &Ended) -> Result<(), String> {
        let mut state = self.state();
        let listener = Listener { who: who.to_string(), line: Arc::clone(line), ended: Arc::clone(ended) };
        match state.listeners.iter_mut().find(|l| l.who == who) {
            Some(theirs) => *theirs = listener,
            None => state.listeners.push(listener),
        }
        if state.running.is_none() {
            let token = (self.0.token)().ok_or(
                "No tunnel token yet: paste it in Settings \u{203a} Sharing & integrations \u{203a} Lounge hosting",
            )?;
            state.put_down();
            let mine = state.generation;
            let (weak, last) = (Arc::downgrade(&self.0), Arc::downgrade(&self.0));
            let heard = move |said: &str| {
                if let Some(inner) = weak.upgrade() {
                    Tunnel(inner).heard(mine, said);
                }
            };
            let over = move |code| {
                if let Some(inner) = last.upgrade() {
                    Tunnel(inner).over(mine, code);
                }
            };
            state.running = Some((self.0.start)(&token, Arc::new(heard), Arc::new(over))?);
            return Ok(());
        }
        // Every connection up is said again to a door that joins, or a drop of one would read to it as all of them lost.
        let up: Vec<String> = state.registered.values().cloned().collect();
        drop(state);
        for said in &up {
            line(said);
        }
        Ok(())
    }

    /// `release(who)`: it wants the tunnel no longer; the program stops when nobody does.
    pub fn release(&self, who: &str) {
        let mut state = self.state();
        state.listeners.retain(|l| l.who != who);
        let stop = if state.listeners.is_empty() { state.put_down() } else { None };
        drop(state);
        if let Some(stop) = stop {
            stop();
        }
    }

    /// `restart()`: the program started afresh for everyone who wants it, with the token as it is now.
    ///
    /// # Errors
    ///
    /// As [`Tunnel::want`].
    pub fn restart(&self) -> Result<(), String> {
        let mut state = self.state();
        let stop = state.put_down();
        let all: Vec<(String, Line, Ended)> =
            state.listeners.iter().map(|l| (l.who.clone(), Arc::clone(&l.line), Arc::clone(&l.ended))).collect();
        drop(state);
        if let Some(stop) = stop {
            stop();
        }
        all.iter().try_for_each(|(who, line, ended)| self.want(who, line, ended))
    }

    fn heard(&self, mine: u64, said: &str) {
        let mut state = self.state();
        if state.generation != mine {
            return;
        }
        if let Some(up) = tunnel_health::next(&state.links, said) {
            if said.contains(REGISTERED)
                && let Some(new) = up.difference(&state.links).next().copied()
            {
                state.registered.insert(new, said.to_string());
            }
            state.registered.retain(|link, _| up.contains(link));
            state.links = up;
        }
        let all: Vec<Line> = state.listeners.iter().map(|l| Arc::clone(&l.line)).collect();
        drop(state);
        for line in all {
            line(said);
        }
    }

    fn over(&self, mine: u64, code: i32) {
        let mut state = self.state();
        if state.generation != mine {
            return;
        }
        state.put_down();
        let all: Vec<Ended> = state.listeners.iter().map(|l| Arc::clone(&l.ended)).collect();
        drop(state);
        for ended in all {
            ended(code);
        }
    }
}

/// `cloudflared`, on the PATH or where its installers put it; none where it is not installed.
#[must_use]
pub fn cloudflared() -> Option<PathBuf> {
    let name = if cfg!(windows) { "cloudflared.exe" } else { "cloudflared" };
    let path = env::var_os("PATH").unwrap_or_default();
    let programs = ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(env::var_os);
    let known = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from);
    let folders = env::split_paths(&path).chain(known).chain(programs.map(|p| PathBuf::from(p).join("cloudflared")));
    first_of(folders, name)
}

/// The first of the folders that has such a program: never one named from wherever the app was started.
fn first_of(mut folders: impl Iterator<Item = PathBuf>, name: &str) -> Option<PathBuf> {
    folders.find_map(|folder| Some(folder.join(name)).filter(|file| folder.is_absolute() && runnable(file)))
}

pub(crate) fn runnable(file: &std::path::Path) -> bool {
    let Ok(about) = file.metadata() else { return false };
    #[cfg(unix)]
    let may = std::os::unix::fs::PermissionsExt::mode(&about.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let may = true;
    about.is_file() && may
}

/// What the app keeps of the program it began, so that one it could not end itself is ended by its next start.
pub trait Left: Send + Sync {
    /// It began, with this number.
    fn began(&self, pid: u32);
    /// Ends one that was left, if it is still there; whether it was.
    fn end(&self) -> bool;
}

/// How `find`'s program is run as a tunnel ([`Start`]), once what was `left` of another is ended.
pub fn running(find: fn() -> Option<PathBuf>, left: impl Left + 'static) -> Start {
    Box::new(move |token, line, ended| {
        left.end();
        let missing = "cloudflared is not installed: see Settings \u{203a} Sharing & integrations \u{203a} Lounge hosting for how to add it";
        run(&find().ok_or(missing)?, token, &left, (line, ended))
    })
}

fn run(program: &std::path::Path, token: &str, left: &impl Left, (line, ended): (Line, Ended)) -> Result<Stop, String> {
    let failed = |why: std::io::Error| format!("cloudflared could not start: {why}");
    let (from, to) = std::io::pipe().map_err(failed)?;
    let mut command = Command::new(program);
    command.args(["tunnel", "--no-autoupdate", "run"]).env("TUNNEL_TOKEN", token).stdin(Stdio::null());
    command.stdout(to.try_clone().map_err(failed)?).stderr(to);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // No console window of its own.
    let child = command.spawn().map_err(failed)?;
    left.began(child.id());
    let child = Arc::new(Mutex::new(child));
    // This side's own end of the pipe, or its reader would never see the last of it.
    drop(command);
    let theirs = Arc::clone(&child);
    let reads = move || {
        let mut from = BufReader::new(from);
        while let Some(said) = one_line(&mut from) {
            line(&said);
        }
        ended(code_of(&theirs));
    };
    if let Err(why) = thread::Builder::new().name("the Lounge's tunnel".into()).spawn(reads) {
        stop(&child);
        return Err(failed(why));
    }
    Ok(Box::new(move || stop(&child)))
}

fn stop(child: &Mutex<Child>) {
    let _ = child.lock().unwrap_or_else(PoisonError::into_inner).kill();
}

/// The code a program left, once it has: waited for a little at a time, so that it can be stopped meanwhile.
fn code_of(child: &Mutex<Child>) -> i32 {
    loop {
        match child.lock().unwrap_or_else(PoisonError::into_inner).try_wait() {
            Ok(Some(status)) => return status.code().unwrap_or(-1),
            Ok(None) => {}
            Err(_) => return -1,
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// The next line, as much of it as is read; none at the end.
fn one_line(from: &mut impl BufRead) -> Option<String> {
    let mut raw = Vec::new();
    let read = from.by_ref().take(LONGEST).read_until(b'\n', &mut raw).ok()?;
    if read == 0 {
        return None;
    }
    if raw.last() != Some(&b'\n') {
        from.skip_until(b'\n').ok()?;
    }
    Some(kotlin::trim_end(&String::from_utf8_lossy(&raw)).to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::first_of;

    #[test]
    fn a_program_is_never_taken_from_wherever_the_app_was_started() {
        // The tests are started in the crate's own folder: `.` and an empty part of the PATH are that one.
        let name = "a-program-of-this-test";
        let here = std::env::current_dir().expect("a folder");
        let dir = tempfile::tempdir_in(&here).expect("a folder in it");
        let file = dir.path().join(name);
        std::fs::write(&file, "").expect("written");
        let relative = PathBuf::from(dir.path().file_name().expect("its name"));
        let found = |folder: &PathBuf| first_of([PathBuf::new(), folder.clone()].into_iter(), name);
        assert_eq!(found(&dir.path().to_path_buf()), None, "it may not be run");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("set");
        assert!(relative.join(name).exists(), "it would be found");
        assert_eq!(found(&relative), None);
        assert_eq!(found(&dir.path().to_path_buf()), Some(file));
    }
}
