//! A command-line app while it runs (`AiDesk.lines` and `AiDesk.run`): its words a line at a time, words written to it as they
//! come, and its end. Its arguments are a list, never a shell's line.
//!
//! **Ending a run ends whatever it began**, and no run outlives the app, however the app ends:
//!
//! - on Linux and macOS a program is begun as the head of a group of its own, and the group is what is ended; a small shell
//!   beside it holds the other end of a pipe of the app's and ends the group when the app is gone;
//! - on Windows it is put in a job that the system ends with the app.
//!
//! Kotlin ends a program's children only when it is stopped. Here a program that ended by itself takes what it left with it.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_net::live::{self, Also, Stop};

/// How long a program that was asked to end may take, and how long its last words are waited for.
const GRACE: Duration = Duration::from_secs(2);
/// The longest line read of one: a tool's pictures come in a line.
const LONGEST: usize = 64 * 1024 * 1024;
/// How many lines of its errors are kept, the last of them.
const ERRORS: usize = 20;
/// As many of a program that is run for what it says.
const ALL_ERRORS: usize = 400;

/// A program to begin.
#[derive(Clone, Default)]
pub struct Start {
    /// The program, by its whole path, and its arguments.
    pub args: Vec<String>,
    /// The folder it works in, made when it is not there.
    pub folder: Option<PathBuf>,
    /// What its environment has beside the app's own.
    pub env: Vec<(String, String)>,
    /// What is written to it first.
    pub stdin: Option<String>,
}

impl std::fmt::Debug for Start {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Its environment may hold a token, and its words are a person's.
        f.debug_struct("Start").field("program", &self.args.first()).finish_non_exhaustive()
    }
}

/// What comes of a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Got {
    /// A line it printed.
    Line(String),
    /// It ended, or could not be begun (-1): the last of its errors.
    Exit {
        /// Its code; 128 and a signal's number when one ended it.
        code: i32,
        /// The last of what it said of errors.
        errors: String,
    },
    /// Nothing yet.
    Nothing,
    /// It was stopped.
    Stopped,
}

/// `ProcessResult`: a program run to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// Its code, -1 when it could not be begun or took too long.
    pub code: i32,
    /// What it printed.
    pub out: String,
    /// What it said of errors.
    pub errors: String,
}

/// A program under way. Letting go of it ends it.
#[derive(Debug)]
pub struct Running {
    come: Receiver<Got>,
    feed: Option<Sender<String>>,
    group: Option<Arc<Group>>,
    stop: Stop,
    over: bool,
    /// Lets the stop go of it with it.
    held: Option<Also>,
}

/// Begins it. With `open`, more can be written to it ([`Running::feed`]) until [`Running::close`]; without, its input ends
/// after the first words. One that cannot be begun says so as its end.
#[must_use]
pub fn begin(start: &Start, open: bool, stop: &Stop) -> Running {
    begun(start, open, stop, ERRORS)
}

fn begun(start: &Start, open: bool, stop: &Stop, errors: usize) -> Running {
    let (tell, come) = channel();
    let mut running = Running { come, feed: None, group: None, stop: stop.clone(), over: false, held: None };
    match spawned(start) {
        Err(why) => {
            let _ = tell.send(Got::Exit { code: -1, errors: why });
        }
        Ok((child, group)) => {
            let group = Arc::new(group);
            let (feed, more) = channel();
            running.feed = open.then_some(feed);
            running.group = Some(group.clone());
            // Before it is heard: one stopped meanwhile is ended here and now.
            let (ends, told) = (group.clone(), tell.clone());
            running.held = Some(stop.also(move || {
                ends.end();
                let _ = told.send(Got::Stopped);
            }));
            heard(child, group, start.stdin.clone(), more, tell, errors);
        }
    }
    running
}

fn spawned(start: &Start) -> Result<(Child, Group), String> {
    let program = start.args.first().ok_or("No program was named.")?;
    let failed = |why: std::io::Error| format!("Could not start {program}: {why}");
    let mut command = Command::new(program);
    command.args(&start.args[1..]).envs(start.env.iter().map(|(k, v)| (k, v)));
    if let Some(folder) = &start.folder {
        std::fs::create_dir_all(folder).map_err(failed)?;
        command.current_dir(folder);
    }
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    group::apart(&mut command);
    let mut child = command.spawn().map_err(failed)?;
    match Group::of(&child) {
        Ok(group) => Ok((child, group)),
        Err(why) => {
            // One that could not be held to the app is not left to run.
            let _ = child.kill();
            let _ = child.wait();
            Err(failed(why))
        }
    }
}

/// The threads of a program: its input, its words, its errors, and its end.
fn heard(
    mut child: Child,
    group: Arc<Group>,
    first: Option<String>,
    more: Receiver<String>,
    tell: Sender<Got>,
    errors: usize,
) {
    let (input, output, wrong) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let named = |name: &str| thread::Builder::new().name(name.into());
    // Each of these ends when the program does, or when whoever listens is gone: one that cannot begin leaves its pipe shut.
    drop(named("neue-cli-in").spawn(move || written(input, first, &more)));
    let (read, done) = channel::<()>();
    let (words, said) = (tell.clone(), read.clone());
    drop(named("neue-cli-out").spawn(move || {
        let _done = said;
        if let Some(mut output) = output {
            let _ = live::lines(&mut output, (LONGEST, usize::MAX), &mut |line| words.send(Got::Line(line)).is_ok());
        }
    }));
    let last = Arc::new(Mutex::new(Vec::new()));
    let kept = last.clone();
    drop(named("neue-cli-err").spawn(move || {
        let _done = read;
        if let Some(mut wrong) = wrong {
            let _ = live::lines(&mut wrong, (LONGEST, usize::MAX), &mut |line| {
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                if kept.len() == errors {
                    kept.remove(0);
                }
                kept.push(line);
                true
            });
        }
    }));
    let ends = group.clone();
    let waits = named("neue-cli-end").spawn(move || {
        let code = group.wait(&mut child, &done);
        let errors = last.lock().unwrap_or_else(PoisonError::into_inner).join("\n");
        let _ = tell.send(Got::Exit { code, errors });
        group.settle();
    });
    if waits.is_err() {
        ends.end();
    }
}

/// Its input: the first words, then each as it comes; shut when no more can come.
fn written(input: Option<ChildStdin>, first: Option<String>, more: &Receiver<String>) {
    let Some(mut input) = input else { return };
    let mut next = first;
    loop {
        // One that no longer reads is not written to; what it was not given is not said to have reached it.
        if let Some(words) = next
            && input.write_all(words.as_bytes()).and_then(|()| input.flush()).is_err()
        {
            return;
        }
        next = match more.recv() {
            Ok(words) => Some(words),
            Err(_) => return,
        };
    }
}

impl Running {
    /// The next that comes of it, waited for, or for `within` at most. After the end it says that nothing comes.
    pub fn got(&mut self, within: Option<Duration>) -> Got {
        if self.stop.stopped() {
            self.over = true;
            return Got::Stopped;
        }
        if self.over {
            return Got::Nothing;
        }
        let got = match within {
            None => self.come.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(within) => self.come.recv_timeout(within),
        };
        let got = match got {
            _ if self.stop.stopped() => Got::Stopped,
            Ok(got) => got,
            Err(RecvTimeoutError::Timeout) => Got::Nothing,
            Err(RecvTimeoutError::Disconnected) => {
                Got::Exit { code: -1, errors: "The app lost track of the program.".to_string() }
            }
        };
        self.over = matches!(got, Got::Exit { .. } | Got::Stopped);
        got
    }

    /// Writes more to it: whether it could still be given.
    pub fn feed(&self, words: &str) -> bool {
        self.feed.as_ref().is_some_and(|feed| feed.send(words.to_string()).is_ok())
    }

    /// Shuts its input.
    pub fn close(&mut self) {
        self.feed = None;
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(group) = &self.group {
            group.end();
        }
    }
}

/// `AiDesk.run`: a program run to its end, within `most`.
#[must_use]
pub fn run(start: &Start, most: Duration, stop: &Stop) -> Ran {
    let until = Instant::now() + most;
    let mut running = begun(start, false, stop, ALL_ERRORS);
    let mut out: Vec<String> = Vec::new();
    loop {
        let left = until.saturating_duration_since(Instant::now());
        let (code, errors) = match running.got(Some(left)) {
            Got::Line(line) => {
                out.push(line);
                continue;
            }
            Got::Nothing if !left.is_zero() => continue,
            Got::Nothing => (-1, format!("Timed out after {} s", most.as_secs())),
            Got::Exit { code, errors } => (code, errors),
            Got::Stopped => (-1, "Stopped.".to_string()),
        };
        return Ran { code, out: out.join("\n"), errors };
    }
}

use group::Group;

/// Whether all that spoke for a program is read, waited for.
fn read(done: &Receiver<()>) -> bool {
    matches!(done.recv_timeout(GRACE), Err(RecvTimeoutError::Disconnected))
}

#[cfg(unix)]
mod group {
    use super::{Child, Command, Duration, GRACE, Mutex, PoisonError, Receiver, Stdio, read, thread};
    use rustix::process::{self, Pid, Signal, WaitId, WaitIdOptions};
    use std::io;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::ExitStatus;
    use std::sync::Arc;

    /// What the shell beside a program does: it reads a pipe whose other end is the app's, and when that is gone, however
    /// the app ended, it ends the program's group.
    const WATCH: &str = r#"read -r _; kill -s TERM -- "-$0"; sleep 2; kill -s KILL -- "-$0""#;

    /// A program's group, while it is one.
    #[derive(Debug)]
    pub struct Group(Arc<Mutex<Option<Held>>>);

    #[derive(Debug)]
    struct Held {
        /// The group's number is the program's, which stays its own until it is waited for.
        head: Pid,
        watch: Option<Child>,
    }

    pub fn apart(command: &mut Command) {
        command.process_group(0);
    }

    impl Group {
        pub fn of(child: &Child) -> io::Result<Self> {
            let head = i32::try_from(child.id()).ok().and_then(Pid::from_raw);
            let head = head.ok_or_else(|| io::Error::other("it has no number"))?;
            let mut watch = Command::new("/bin/sh");
            watch.args(["-c", WATCH, &head.as_raw_nonzero().to_string()]).process_group(0);
            let watch = watch.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
            Ok(Self(Arc::new(Mutex::new(Some(Held { head, watch: Some(watch) })))))
        }

        fn tell(&self, signal: Signal) -> bool {
            let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            held.as_ref().is_some_and(|held| process::kill_process_group(held.head, signal).is_ok())
        }

        /// Asks it all to end, and ends what has not in a moment.
        pub fn end(&self) {
            if self.tell(Signal::TERM) {
                let again = Self(self.0.clone());
                drop(thread::Builder::new().name("neue-cli-kill".into()).spawn(move || {
                    thread::sleep(GRACE);
                    again.tell(Signal::KILL);
                }));
            }
        }

        /// Waits for the program and then for its words: its code.
        pub fn wait(&self, child: &mut Child, done: &Receiver<()>) -> i32 {
            // Without letting go of its number, so that nobody else has it while its group is ended.
            loop {
                let head = self.0.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|it| it.head);
                let Some(number) = head else { break };
                match process::waitid(WaitId::Pid(number), WaitIdOptions::EXITED | WaitIdOptions::NOWAIT) {
                    Err(rustix::io::Errno::INTR) => {}
                    _ => break,
                }
            }
            if !read(done) {
                // Something it began still holds its words open.
                self.end();
                read(done);
            }
            self.tell(Signal::TERM);
            child.wait().map_or(-1, code)
        }

        /// What the program left is ended for good, and the shell beside it.
        pub fn settle(&self) {
            let left = |this: &Self| {
                let held = this.0.lock().unwrap_or_else(PoisonError::into_inner);
                held.as_ref().is_some_and(|held| process::test_kill_process_group(held.head).is_ok())
            };
            for _ in 0..20 {
                if !left(self) {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            self.tell(Signal::KILL);
            let held = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(mut watch) = held.and_then(|held| held.watch) {
                let _ = watch.kill();
                let _ = watch.wait();
            }
        }
    }

    fn code(status: ExitStatus) -> i32 {
        status.code().or_else(|| status.signal().map(|signal| 128 + signal)).unwrap_or(-1)
    }
}

#[cfg(windows)]
mod group {
    use super::{Child, Command, Mutex, PoisonError, Receiver, read};
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use win32job::{ExtendedLimitInfo, Job};

    /// `CREATE_NO_WINDOW`.
    const NO_WINDOW: u32 = 0x0800_0000;

    /// The job a program and all it begins are in: the system ends them when it is let go of, by the app or with it.
    #[derive(Debug)]
    pub struct Group(Mutex<Option<Job>>);

    pub fn apart(command: &mut Command) {
        command.creation_flags(NO_WINDOW);
    }

    impl Group {
        pub fn of(child: &Child) -> io::Result<Self> {
            let mut limits = ExtendedLimitInfo::new();
            limits.limit_kill_on_job_close();
            let job = Job::create_with_limit_info(&limits).map_err(io::Error::other)?;
            job.assign_process(child.as_raw_handle() as isize).map_err(io::Error::other)?;
            Ok(Self(Mutex::new(Some(job))))
        }

        pub fn end(&self) {
            drop(self.0.lock().unwrap_or_else(PoisonError::into_inner).take());
        }

        /// Waits for the program and then for its words: its code.
        pub fn wait(&self, child: &mut Child, done: &Receiver<()>) -> i32 {
            let code = child.wait().ok().and_then(|status| status.code()).unwrap_or(-1);
            if !read(done) {
                // Something it began still holds its words open.
                self.end();
                read(done);
            }
            code
        }

        /// What the program left is ended.
        pub fn settle(&self) {
            self.end();
        }
    }
}

#[cfg(not(any(unix, windows)))]
compile_error!("a program is ended with what it began on Linux, macOS and Windows alone");
