//! `WorldPython.kt` and `WorldPython.jvm.kt`: Python for a world's scripts, on the desk. It is the person's own Python, in a
//! process of its own, and it runs with the person's own permissions: nothing can shut a process in as a script is shut
//! in, which is why the page asks nobody but the person whether it may ([`WorldPrefs`], this device's alone).
//!
//! What is done all the same: `-I`, so nothing of the person's own settings or packages is read; an environment of a few
//! names; the world's folder to work in; a time, after which it is ended with every process it began; and its output read
//! a line at a time. On a phone or a tablet there is none.
//!
//! [`WorldPrefs`]: neue_core::stored::generated::WorldPrefs

/// `WorldPython.possible`: whether this system can run Python at all.
pub const POSSIBLE: bool = cfg!(not(target_os = "android"));

/// `Found`: how the Python found is called, and the version it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The program, and what comes before a script's name.
    pub command: Vec<String>,
    /// `Python 3.12.1`.
    pub version: String,
}

/// `Ended`: how a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// Its exit code; none when it was stopped, timed out or never began.
    pub code: Option<i32>,
    /// Why, then.
    pub why: String,
}

#[cfg(not(target_os = "android"))]
pub use desk::{find, run};

#[cfg(target_os = "android")]
pub use none::{find, run};

/// What a run is given.
#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    /// The folder it works in.
    pub dir: &'a std::path::Path,
    /// The script and what it is given.
    pub args: &'a [String],
    /// Its time, in seconds.
    pub seconds: u32,
}

#[cfg(target_os = "android")]
mod none {
    use super::{Ended, Found, Job};

    /// `find(path)`: none here.
    #[must_use]
    pub fn find(_: &str) -> Option<Found> {
        None
    }

    /// `run(…)`: nothing runs here.
    pub fn run(_: &Found, _: Job<'_>, _: impl Fn(&str, bool) + Send + Sync, _: impl Fn() -> bool) -> Ended {
        Ended { code: None, why: "Python does not run on this device.".to_string() }
    }
}

#[cfg(not(target_os = "android"))]
mod desk {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Child, Command, Stdio};
    use std::sync::Arc;
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::thread;
    use std::time::{Duration, Instant};

    use neue_core::kotlin;

    use super::{Ended, Found, Job};

    /// The names of the environment a run keeps.
    const KEEP: [&str; 9] = ["PATH", "SYSTEMROOT", "COMSPEC", "PATHEXT", "TEMP", "TMP", "WINDIR", "LANG", "LC_ALL"];
    const LOOK: Duration = Duration::from_millis(50);
    /// The longest line heard in one piece: a longer one comes in several.
    const LINE: u64 = 1 << 20;

    /// `find(path)`: the Python at `path`, or on the PATH when that is blank.
    #[must_use]
    pub fn find(path: &str) -> Option<Found> {
        let path = kotlin::trim(path);
        let tried: &[&[&str]] = if !path.is_empty() {
            &[&[path]]
        } else if cfg!(windows) {
            &[&["py", "-3"], &["python"], &["python3"]]
        } else {
            &[&["python3"], &["python"]]
        };
        tried.iter().find_map(|command| {
            let version = version(command)?;
            Some(Found { command: command.iter().map(ToString::to_string).collect(), version })
        })
    }

    /// What `command --version` says, when it is a Python 3 and says so within five seconds.
    fn version(command: &[&str]) -> Option<String> {
        let (program, before) = command.split_first()?;
        let mut asked = Command::new(program);
        asked.args(before).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = quiet(&mut asked).spawn().ok()?;
        let out = child.stdout.take()?;
        let (tell, told) = mpsc::channel();
        let heard = thread::Builder::new().name("python-version".to_string()).spawn(move || {
            let mut said = Vec::new();
            let _ = out.take(1_000).read_to_end(&mut said);
            let _ = tell.send(kotlin::decode_to_string(&said));
        });
        let said = heard.ok().and_then(|_| told.recv_timeout(Duration::from_secs(5)).ok());
        let until = Instant::now() + Duration::from_secs(1);
        let well = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) if said.is_some() && Instant::now() < until => thread::sleep(Duration::from_millis(5)),
                _ => {
                    end(&mut child);
                    break false;
                }
            }
        };
        said.map(|s| kotlin::trim(&s).to_string()).filter(|s| well && s.starts_with("Python 3"))
    }

    /// `run(python, dir, args, seconds, onLine, stop)`: holds the caller until it ends. `line` hears each line, and whether
    /// it was an error's; `stop` is asked as it runs.
    pub fn run(
        python: &Found,
        job: Job<'_>,
        line: impl Fn(&str, bool) + Send + Sync + 'static,
        stop: impl Fn() -> bool,
    ) -> Ended {
        let ended = |why: String| Ended { code: None, why };
        let Some((program, before)) = python.command.split_first() else {
            return ended("Python could not start: it has no name".to_string());
        };
        let mut command = Command::new(program);
        // `-I` passes over whatever the environment says of Python, so that it speaks UTF-8 is said here: on Windows it would speak
        // the computer's old code page (B1582).
        command.args(before).args(["-I", "-u", "-X", "utf8"]).args(job.args).current_dir(job.dir).env_clear();
        let kept = std::env::vars_os().filter(|(name, _)| name.to_str().is_some_and(keeps));
        command.envs(kept).env("HOME", job.dir).env("USERPROFILE", job.dir);
        command.env("MPLBACKEND", "Agg");
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = match quiet(&mut command).spawn() {
            Ok(child) => child,
            Err(error) => return ended(format!("Python could not start: {error}")),
        };
        // Each reader holds one end of this: when both are done, nobody does.
        let (reading, read) = mpsc::channel::<()>();
        let line = Arc::new(line);
        if let Some(out) = child.stdout.take() {
            listen(out, false, &line, &reading);
        }
        if let Some(errors) = child.stderr.take() {
            listen(errors, true, &line, &reading);
        }
        drop(reading);
        let deadline = Instant::now() + Duration::from_secs(u64::from(job.seconds));
        let came = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status.code().unwrap_or(-1)),
                Ok(None) => {}
                Err(error) => break Err(format!("Python was lost: {error}")),
            }
            if stop() {
                break Err("Stopped.".to_string());
            }
            if Instant::now() > deadline {
                break Err(format!("Stopped: past {} seconds.", job.seconds));
            }
            thread::sleep(LOOK);
        };
        if came.is_err() {
            end(&mut child);
        }
        // The last of what it said. What it began and left running still holds the line, and ends with it.
        if read.recv_timeout(Duration::from_secs(1)) == Err(RecvTimeoutError::Timeout) {
            end_all(child.id());
            let _ = read.recv_timeout(Duration::from_secs(1));
        }
        match came {
            Ok(code) => Ended { code: Some(code), why: String::new() },
            Err(why) => ended(why),
        }
    }

    fn keeps(name: &str) -> bool {
        KEEP.iter().any(|k| if cfg!(windows) { k.eq_ignore_ascii_case(name) } else { *k == name })
    }

    fn listen(
        from: impl Read + Send + 'static,
        error: bool,
        line: &Arc<impl Fn(&str, bool) + Send + Sync + 'static>,
        reading: &mpsc::Sender<()>,
    ) {
        let (line, held) = (Arc::clone(line), reading.clone());
        let hear = move || {
            let _held = held;
            let mut from = BufReader::new(from);
            let mut bytes = Vec::new();
            loop {
                bytes.clear();
                match from.by_ref().take(LINE).read_until(b'\n', &mut bytes) {
                    Ok(0) | Err(_) => return,
                    Ok(_) => {}
                }
                let whole = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
                let said = kotlin::decode_to_string(whole.strip_suffix(b"\r").unwrap_or(whole));
                // A bar drawn over itself is a line each time, as Java reads one.
                for part in said.split('\r') {
                    line(part, error);
                }
            }
        };
        let name = if error { "Python's errors" } else { "Python's output" };
        let _ = thread::Builder::new().name(name.to_string()).spawn(hear);
    }

    /// In a group of its own, with no window.
    fn quiet(command: &mut Command) -> &mut Command {
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(command, 0);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(command, NO_WINDOW);
        command
    }

    /// `CREATE_NO_WINDOW`.
    #[cfg(windows)]
    const NO_WINDOW: u32 = 0x0800_0000;

    /// Ends it and every process it began.
    fn end(child: &mut Child) {
        end_all(child.id());
        let _ = child.kill();
        let _ = child.wait();
    }

    #[cfg(unix)]
    fn end_all(id: u32) {
        let group = i32::try_from(id).ok().and_then(rustix::process::Pid::from_raw);
        if let Some(group) = group {
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
        }
    }

    #[cfg(windows)]
    fn end_all(id: u32) {
        let mut ending = Command::new("taskkill");
        ending.args(["/T", "/F", "/PID", &id.to_string()]);
        ending.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let _ = quiet(&mut ending).status();
    }
}
