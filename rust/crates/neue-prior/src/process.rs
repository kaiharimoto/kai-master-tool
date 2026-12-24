//! The person's Python as a process of its own (`MapperTrainer.jvm.kt`): what it prints handed over a line at a time, and an
//! end it always comes to.
//!
//! **It is paused by its stop file**: the trainer sees it before its next step, saves its checkpoint and ends by itself, and
//! goes on from there another day. It is ended by force only when it has not done so in time, and as the app closes none is
//! left behind.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::duel::mapper::train::trainer::Found;

/// How long a trainer may take to stop once its stop file is there (`STOP_GRACE_MS`).
const GRACE: Duration = Duration::from_mins(5);
/// The same as the app closes, which waits for it.
const CLOSING: Duration = Duration::from_secs(3);
/// How often a process is looked at.
const LOOK: Duration = Duration::from_millis(100);
/// How many lines of its errors are kept, and how many of them say what went wrong.
const ERRORS: usize = 60;
const TAIL: usize = 4;

/// How a process ended: its code, or why it was ended; and the last it said was wrong.
pub(crate) struct Ended {
    /// None when it was ended by force, or could not be started.
    pub code: Option<i32>,
    why: String,
    errors: Vec<String>,
}

impl Ended {
    fn never(why: String) -> Self {
        Ended { code: None, why, errors: Vec::new() }
    }

    /// `tail()`: what to say of a failure.
    pub fn tail(&self) -> String {
        let last = self.errors[self.errors.len().saturating_sub(TAIL)..].join(" ");
        let said = if !last.trim_ascii().is_empty() {
            last
        } else if !self.why.is_empty() {
            self.why.clone()
        } else {
            format!("exit code {}", self.code.map_or_else(|| "null".to_string(), |code| code.to_string()))
        };
        said.chars().take(600).collect()
    }
}

/// What is run, and for how long at most.
pub(crate) struct Run<'a> {
    /// The person's Python.
    pub python: &'a Found,
    /// The folder it runs in, which its modules are found in too.
    pub dir: Option<&'a Path>,
    /// What it is asked.
    pub args: &'a [&'a str],
    /// How long it may take.
    pub most: Duration,
    /// The file it stops by; without one it is ended at once when it is to stop.
    pub stop_file: Option<&'a Path>,
    /// Asked whether it is to stop.
    pub stop: &'a dyn Fn() -> bool,
}

/// The processes running now, and whether the app is closing.
#[derive(Default)]
pub(crate) struct Running {
    closing: AtomicBool,
    count: Mutex<usize>,
    ended: Condvar,
}

/// One of them, until it is let go of.
struct Counted<'a>(&'a Running);

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        *self.0.count.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        self.0.ended.notify_all();
    }
}

/// A line it printed, and whether it was of an error.
type Line = (bool, String);

fn reads(name: &str, from: impl Read + Send + 'static, error: bool, to: Sender<Line>) -> std::io::Result<()> {
    let read = move || {
        let mut from = BufReader::new(from);
        let mut line = Vec::new();
        while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            let said = String::from_utf8_lossy(&line).trim_end_matches(['\n', '\r']).to_string();
            line = Vec::new();
            if to.send((error, said)).is_err() {
                return;
            }
        }
    };
    thread::Builder::new().name(name.to_string()).spawn(read).map(|_| ())
}

/// A process and all it started, ended now: the last resort.
fn end(child: &mut Child) {
    let id = child.id();
    let mut all = if cfg!(windows) {
        let mut all = quiet("taskkill");
        all.args(["/T", "/F", "/PID", &id.to_string()]);
        all
    } else {
        // It leads a group of its own ([`apart`]).
        let mut all = quiet("kill");
        all.args(["-KILL", "--", &format!("-{id}")]);
        all
    };
    let _ = all.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = child.kill();
    let _ = child.wait();
}

/// A program of no window of its own.
pub(crate) fn quiet(program: &str) -> Command {
    #[allow(unused_mut)] // Only Windows changes it.
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// `CREATE_NO_WINDOW`.
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    command
}

/// The same at the head of a group of its own, so that it can be ended with whatever it starts.
fn apart(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    #[cfg(not(unix))]
    let _ = command;
}

impl Running {
    /// The app is closing.
    pub fn closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    /// Every one of them asked to stop, and this waits until none is left.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        let mut count = self.count.lock().unwrap_or_else(PoisonError::into_inner);
        // Each is ended by the thread that runs it, in its time and a little for the ending; past that the app closes anyway.
        let until = Instant::now() + CLOSING + Duration::from_secs(2);
        while *count > 0 {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            count = self.ended.wait_timeout(count, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// `run(…)`: a process run to its end, whatever that is, each line it prints handed to `on_out` as it comes.
    pub fn run(self: &Arc<Self>, what: &Run<'_>, on_out: &mut dyn FnMut(&str)) -> Ended {
        *self.count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        let _counted = Counted(self);
        if self.closing() {
            return Ended::never("Stopped.".to_string());
        }
        // One left by a trainer that was ended before it saw it would stop this one as it begins.
        if let Some(file) = what.stop_file {
            let _ = std::fs::remove_file(file);
        }
        let mut child = match start(what) {
            Ok(child) => child,
            Err(why) => return Ended::never(format!("Python could not start: {why}")),
        };
        let (to, lines) = mpsc::channel::<Line>();
        let (out, err) = (child.stdout.take(), child.stderr.take());
        let reading = out.map_or(Ok(()), |out| reads("the trainer's output", out, false, to.clone()));
        let reading = reading.and(err.map_or(Ok(()), |err| reads("the trainer's errors", err, true, to)));
        if let Err(why) = reading {
            end(&mut child);
            return Ended::never(format!("Python could not be read: {why}"));
        }
        let mut errors: Vec<String> = Vec::new();
        let mut hear = |(error, line): Line| {
            if !error {
                on_out(&line);
                return;
            }
            errors.push(line);
            if errors.len() > ERRORS {
                errors.remove(0);
            }
        };
        let (begun, mut asked, mut why) = (Instant::now(), None::<Instant>, String::new());
        loop {
            let over = match lines.recv_timeout(LOOK) {
                Ok(line) => {
                    hear(line);
                    lines.try_iter().take(ERRORS).for_each(&mut hear);
                    false
                }
                Err(RecvTimeoutError::Timeout) => false,
                // Both ends are closed: it is over, or as good as.
                Err(RecvTimeoutError::Disconnected) => {
                    thread::sleep(LOOK / 10);
                    true
                }
            };
            if child.try_wait().is_ok_and(|ended| ended.is_some()) {
                break;
            }
            let closing = self.closing();
            if asked.is_none() && (closing || (what.stop)()) {
                asked = Some(Instant::now());
                match what.stop_file {
                    Some(file) => {
                        let _ = file.parent().map(std::fs::create_dir_all);
                        // One that cannot be written stops nothing: the process is ended when its time is up.
                        let _ = std::fs::write(file, "stop");
                    }
                    None => why = "Stopped.".to_string(),
                }
            }
            let grace = if closing { CLOSING } else { GRACE };
            if asked.is_some_and(|at| at.elapsed() > grace) {
                why = format!("It did not stop within {} minutes of being asked.", GRACE.as_secs() / 60);
            }
            if begun.elapsed() > what.most {
                why = format!("Stopped: past {} minutes.", what.most.as_secs() / 60);
            }
            if !why.is_empty() || (over && begun.elapsed() > what.most) {
                end(&mut child);
                break;
            }
        }
        // What it said last, which may still be on its way; a program it started may hold the other end open.
        let until = Instant::now() + Duration::from_secs(2);
        while let Ok(line) = lines.recv_timeout(until.saturating_duration_since(Instant::now())) {
            hear(line);
        }
        let code = if why.is_empty() { child.wait().ok().and_then(|ended| ended.code()) } else { None };
        Ended { code, why, errors }
    }
}

fn start(what: &Run<'_>) -> std::io::Result<Child> {
    let (program, before) = what.python.command.split_first().ok_or(std::io::ErrorKind::NotFound)?;
    let mut command = quiet(program);
    command.args(before).arg("-u").args(what.args);
    if let Some(dir) = what.dir {
        let own = std::env::var_os("PYTHONPATH").filter(|own| !own.is_empty());
        let paths = std::iter::once(dir.as_os_str().to_os_string()).chain(own);
        let mut joined = std::ffi::OsString::new();
        for path in paths {
            if !joined.is_empty() {
                joined.push(if cfg!(windows) { ";" } else { ":" });
            }
            joined.push(path);
        }
        command.current_dir(dir).env("PYTHONPATH", joined);
    }
    command.env("PYTHONIOENCODING", "utf-8").env("PYTHONUNBUFFERED", "1");
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    apart(&mut command);
    command.spawn()
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use neue_core::duel::mapper::train::trainer::Found;

    use super::{Run, Running};

    /// A trainer as `sh` runs one: it ends by its stop file, or says that it got to its end.
    const STEPS: &str = "echo began\nfor i in 1 2 3 4 5 6; do\n[ -e \"$1\" ] && echo stopped && exit 0\nsleep 0.2\ndone\necho finished\n";

    #[test]
    fn a_stop_file_left_behind_stops_nothing_and_one_asked_for_does() {
        let dir = tempfile::tempdir().expect("a folder");
        let (script, stop) = (dir.path().join("steps.sh"), dir.path().join("stop"));
        std::fs::write(&script, STEPS).expect("written");
        std::fs::write(&stop, "stop").expect("written");
        let python = Found { command: vec!["sh".into()], version: String::new() };
        let args = [script.to_str().expect("a name"), stop.to_str().expect("a name")];
        let asked = AtomicBool::new(false);
        let runs = |asks: bool| {
            let mut said = Vec::new();
            let run = Run {
                python: &python,
                dir: None,
                args: &args,
                most: Duration::from_secs(30),
                stop_file: Some(&stop),
                stop: &|| asked.load(Ordering::SeqCst),
            };
            Arc::new(Running::default()).run(&run, &mut |line| {
                asked.store(asks, Ordering::SeqCst);
                said.push(line.to_string());
            });
            said
        };
        assert_eq!(runs(false), ["began", "finished"]);
        assert_eq!(runs(true), ["began", "stopped"]);
    }

    #[test]
    fn one_that_goes_on_past_its_time_is_ended() {
        let dir = tempfile::tempdir().expect("a folder");
        let script = dir.path().join("sleeps.sh");
        std::fs::write(&script, "sleep 20\n").expect("written");
        let python = Found { command: vec!["sh".into()], version: String::new() };
        let (args, begun) = ([script.to_str().expect("a name")], Instant::now());
        let most = Duration::from_millis(300);
        let run = Run { python: &python, dir: None, args: &args, most, stop_file: None, stop: &|| false };
        let ended = Arc::new(Running::default()).run(&run, &mut |_| ());
        assert!(ended.code.is_none() && ended.tail().starts_with("Stopped: past"), "{}", ended.tail());
        assert!(begun.elapsed() < Duration::from_secs(10));
    }
}
