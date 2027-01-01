//! `AiDesk` (`neue/ai/AiPlatform.jvm.kt`), but for its server: the command-line apps the person installed, found
//! ([`find`]), run to their end ([`run`]) or read a line at a time while words are fed to them ([`lines`]), and a terminal
//! to sign in with ([`terminal`]).
//!
//! - **Arguments are a list**, never a shell's line. On Windows, where a `.cmd` is what npm installs, the standard library
//!   writes each argument so that `cmd.exe` reads it whole, and refuses the few it could not.
//! - **The environment** is the app's own, as Kotlin's is, with the PATH a terminal would have and what the launch adds.
//! - **Ending one ends what it began**, and none outlives the app, however the app ends ([`tree`]).
//! - Everything read is bounded, and a stop is heard in every state: nobody waits here for a program to agree.
//!
//! On a phone or a tablet nothing is started: [`CAN_RUN`] is false, and each of these answers so.

pub mod find;
pub mod terminal;
mod tree;

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::kotlin;
use neue_net::live::{Also, Stop};
use tree::{Pipes, Tree};

/// `AiDesk.canRunCli`: whether this device can start a program at all.
pub const CAN_RUN: bool = cfg!(not(target_os = "android"));

/// The longest line read of a program: a whole answer with its pictures is far under it.
pub const LONGEST: usize = 32 * 1024 * 1024;
/// What a program that was stopped says of itself.
const STOPPED: &str = "Stopped";
/// How many of its last lines of errors are kept, and how much of each.
const ERRORS: usize = 20;
const ERROR: usize = 8 * 1024;
/// The most kept of what a program run to its end says; the rest is read and let go.
const SAID: usize = 4 * 1024 * 1024;
/// How many lines wait to be read before the program is made to.
const WAITING: usize = 256;

/// What is started.
#[derive(Clone, Default)]
pub struct Launch {
    /// The program and its arguments.
    pub args: Vec<String>,
    /// What is written to it first.
    pub stdin: Option<String>,
    /// Where it runs: made when it is not there.
    pub work_dir: Option<PathBuf>,
    /// What is added to its environment: a token may be there.
    pub env: Vec<(String, String)>,
}

/// By its program and how much it is given: what is given may be the person's words, or a token.
impl std::fmt::Debug for Launch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Launch")
            .field("program", &self.args.first())
            .field("arguments", &self.args.len().saturating_sub(1))
            .finish_non_exhaustive()
    }
}

/// `ProcessResult`: a finished program, its exit code and what it printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// Its exit code, -1 when it never began or was ended.
    pub exit: i32,
    /// What it said.
    pub out: String,
    /// Its errors, or why it did not end by itself.
    pub err: String,
}

impl Ran {
    /// `ok`.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.exit == 0
    }
}

/// `ProcessLine`, and what else may come of waiting for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// A line it printed, without its end.
    Line(String),
    /// It ended: the last that comes, again for whoever asks again.
    Exit {
        /// Its exit code, -1 when it never began.
        code: i32,
        /// Its last lines of errors.
        errors: String,
    },
    /// Nothing came in the time given.
    Quiet,
    /// It was stopped, and is ended.
    Stopped,
}

fn named(name: &str, does: impl FnOnce() + Send + 'static) -> io::Result<()> {
    thread::Builder::new().name(name.to_string()).spawn(does).map(drop)
}

/// The program begun, or why it could not be, by its name and never by its arguments.
fn begin(launch: &Launch, path: &OsStr) -> Result<(Tree, Pipes), String> {
    let program = launch.args.first().map_or("", String::as_str);
    let begun = launch.work_dir.as_deref().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| {
        // The program's own folder first, so a `node` beside an app npm installed is found.
        let beside = Path::new(program).parent().filter(|p| !p.as_os_str().is_empty());
        tree::begin(launch, &find::path_with(beside, path))
    });
    begun.map_err(|why| format!("Cannot run program \"{program}\": {why}"))
}

/// `AiDesk.run(args, stdin, workDir, env, timeoutMs)`: a program run to its end, or for as long as `within`. Kotlin's is not
/// told of a stop.
#[must_use]
pub fn run(launch: &Launch, within: Duration, stop: &Stop) -> Ran {
    let Some(path) = find::login_path(stop) else { return Ran { exit: -1, out: String::new(), err: STOPPED.into() } };
    run_with(launch, path, within, stop)
}

/// [`run`], with `path` for its PATH: how the login shell itself is asked for one.
fn run_with(launch: &Launch, path: &OsStr, within: Duration, stop: &Stop) -> Ran {
    let until = Instant::now() + within;
    let not = |out: String, err: String| Ran { exit: -1, out, err };
    if stop.stopped() {
        return not(String::new(), STOPPED.to_string());
    }
    let (tree, pipes) = match begin(launch, path) {
        Ok(begun) => begun,
        Err(why) => return not(String::new(), why),
    };
    let (ended, told) = sync_channel(2);
    let stopping = ended.clone();
    let _also = stop.also(move || {
        let _ = stopping.try_send(None);
    });
    let said: [Arc<Mutex<Vec<u8>>>; 2] = [Arc::default(), Arc::default()];
    let words = |n: usize| kotlin::decode_to_string(&said[n].lock().unwrap_or_else(PoisonError::into_inner));
    let (reading, read) = channel::<()>();
    let begun = write(launch.stdin.clone(), pipes.stdin, None)
        .and_then(|()| keep(pipes.stdout, &said[0], reading.clone()))
        .and_then(|()| keep(pipes.stderr, &said[1], reading))
        .and_then(|()| {
            let tree = tree.clone();
            named("a program's end", move || {
                let _ = ended.try_send(Some(tree.wait(&read)));
            })
        });
    if let Err(why) = begun {
        tree.kill();
        return not(String::new(), why.to_string());
    }
    match told.recv_timeout(until.saturating_duration_since(Instant::now())) {
        Ok(Some(exit)) => Ran { exit, out: words(0), err: words(1) },
        Ok(None) => {
            tree.kill();
            not(words(0), STOPPED.to_string())
        }
        Err(_) => {
            tree.kill();
            not(words(0), format!("Timed out after {} s", within.as_millis() / 1000))
        }
    }
}

/// All of `from` read, and as much of it as is kept put in `said`.
fn keep(mut from: Box<dyn Read + Send>, said: &Arc<Mutex<Vec<u8>>>, reading: Sender<()>) -> io::Result<()> {
    let said = Arc::clone(said);
    named("a program's words", move || {
        let _reading = reading;
        let mut chunk = [0; 16 * 1024];
        while let Some(n) = some(&mut *from, &mut chunk) {
            let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
            let room = SAID.saturating_sub(said.len()).min(n);
            said.extend_from_slice(&chunk[..room]);
        }
    })
}

/// The next bytes; none at the end, or when it broke off.
fn some(from: &mut dyn Read, chunk: &mut [u8]) -> Option<usize> {
    loop {
        match from.read(chunk) {
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            n => return n.ok().filter(|n| *n > 0),
        }
    }
}

/// What a program is told: `first`, then whatever is `fed`, until nobody feeds it more.
fn write(first: Option<String>, mut to: Box<dyn Write + Send>, fed: Option<Receiver<String>>) -> io::Result<()> {
    named("a command-line app's input", move || {
        let mut say = |words: &str| to.write_all(words.as_bytes()).and_then(|()| to.flush()).is_ok();
        if first.is_none_or(|first| say(&first)) {
            let _ = fed.is_none_or(|fed| fed.iter().all(|line| say(&line)));
        }
    })
}

/// `AiDesk.lines(args, stdin, workDir, env, feed)`: a program under way, read a line at a time. Letting go of it ends it.
#[derive(Debug)]
pub struct Lines {
    come: Receiver<Next>,
    feed: Option<Sender<String>>,
    tree: Option<Tree>,
    stop: Stop,
    _also: Also,
    over: Option<Next>,
    /// A line that came in the moment it was stopped.
    crossed: Option<String>,
}

/// Starts a program, each line it prints to be asked for with [`Lines::next`]. When it is `fed`, its input stays open after
/// the launch's own words for [`Lines::say`], until [`Lines::close`].
#[must_use]
pub fn lines(launch: &Launch, fed: bool, stop: &Stop) -> Lines {
    let (send, come) = sync_channel(WAITING);
    let waking = send.clone();
    let also = stop.also(move || {
        // One whose lines are full has something to read, and finds the stop behind it.
        let _ = waking.try_send(Next::Stopped);
    });
    let mut made = Lines { come, feed: None, tree: None, stop: stop.clone(), _also: also, over: None, crossed: None };
    // Stopped already, or while the login shell was asked.
    let Some(path) = find::login_path(stop).filter(|_| !stop.stopped()) else { return made };
    let never = |errors: String| Some(Next::Exit { code: -1, errors });
    match begin(launch, path) {
        Err(why) => made.over = never(why),
        Ok((tree, pipes)) => {
            let (more, given) = channel();
            made.feed = fed.then_some(more);
            match listen(launch.stdin.clone(), pipes, fed.then_some(given), &tree, send) {
                Ok(()) => made.tree = Some(tree),
                Err(why) => {
                    tree.kill();
                    made.over = never(why.to_string());
                }
            }
        }
    }
    made
}

/// The threads of a program under way: what goes in, what comes out, its errors, and its end.
fn listen(
    stdin: Option<String>,
    pipes: Pipes,
    fed: Option<Receiver<String>>,
    tree: &Tree,
    send: SyncSender<Next>,
) -> io::Result<()> {
    let Pipes { stdin: to, stdout: mut out, stderr: mut errors } = pipes;
    write(stdin, to, fed)?;
    let tail: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let (reading, read) = channel::<()>();
    let (kept, still) = (Arc::clone(&tail), reading.clone());
    named("a command-line app's errors", move || {
        let _still = still;
        let _ = each(&mut *errors, ERROR, false, &mut |line| {
            let mut tail = kept.lock().unwrap_or_else(PoisonError::into_inner);
            tail.push_back(line);
            if tail.len() > ERRORS {
                tail.pop_front();
            }
            true
        });
    })?;
    let (came, whole) = (send.clone(), Arc::new(Mutex::new(None)));
    let broke = Arc::clone(&whole);
    // A line is waiting for whoever reads slowly.
    let full = Arc::new(AtomicBool::new(false));
    let fills = Arc::clone(&full);
    let ending = tree.clone();
    named("a command-line app's output", move || {
        let _reading = reading;
        // Every line, in order, none dropped: an app prints a line for each word or two.
        if !each(&mut *out, LONGEST, true, &mut |line| {
            fills.store(true, Ordering::SeqCst);
            let taken = came.send(Next::Line(line)).is_ok();
            fills.store(false, Ordering::SeqCst);
            taken
        }) {
            *broke.lock().unwrap_or_else(PoisonError::into_inner) =
                Some("It printed a line longer than the app reads.".to_string());
            ending.kill();
        }
    })?;
    let tree = tree.clone();
    named("a command-line app's end", move || {
        let code = tree.wait(&read);
        // Whoever reads slowly is waited for: its end comes after its last line. What left its group on purpose and holds
        // its output open is not, once it says nothing.
        while read.recv_timeout(tree::LEFT) == Err(RecvTimeoutError::Timeout) && full.load(Ordering::SeqCst) {}
        let broke = whole.lock().unwrap_or_else(PoisonError::into_inner).take();
        let errors = broke.unwrap_or_else(|| {
            let tail = tail.lock().unwrap_or_else(PoisonError::into_inner);
            tail.iter().map(String::as_str).collect::<Vec<_>>().join("\n")
        });
        let _ = send.send(Next::Exit { code, errors });
    })
}

/// Every line of `from` told to `line` until it answers no, however each ends (`\n`, `\r\n` or `\r`), and what is left after
/// the last end. One longer than `longest` ends it, which is answered by no, or is cut there when it is not `strict`.
fn each(from: &mut dyn Read, longest: usize, strict: bool, line: &mut dyn FnMut(String) -> bool) -> bool {
    let mut chunk = [0; 16 * 1024];
    let mut held: Vec<u8> = Vec::new();
    // A `\r` ended the last line, so a `\n` that comes next is the same end.
    let mut returned = false;
    while let Some(n) = some(from, &mut chunk) {
        for part in chunk[..n].split_inclusive(|b| matches!(b, b'\n' | b'\r')) {
            let end = part.last().copied().filter(|b| matches!(b, b'\n' | b'\r'));
            let same = std::mem::replace(&mut returned, end == Some(b'\r'));
            if same && part == b"\n" {
                continue;
            }
            let words = &part[..part.len() - usize::from(end.is_some())];
            if held.len() + words.len() > longest && strict {
                return false;
            }
            held.extend_from_slice(&words[..words.len().min(longest.saturating_sub(held.len()))]);
            if end.is_some() && !line(kotlin::decode_to_string(&std::mem::take(&mut held))) {
                return true;
            }
        }
    }
    if !held.is_empty() {
        line(kotlin::decode_to_string(&held));
    }
    true
}

impl Lines {
    /// What comes next, waited for no longer than `within`, or until something does.
    pub fn next(&mut self, within: Option<Duration>) -> Next {
        if self.stop.stopped() {
            self.end();
            return Next::Stopped;
        }
        if let Some(over) = &self.over {
            return over.clone();
        }
        let gone = || Next::Exit { code: -1, errors: String::new() };
        let next = match within {
            None => self.come.recv().unwrap_or_else(|_| gone()),
            Some(within) => match self.come.recv_timeout(within) {
                Ok(next) => next,
                Err(RecvTimeoutError::Timeout) => Next::Quiet,
                Err(RecvTimeoutError::Disconnected) => gone(),
            },
        };
        // One stopped while a line was on its way says so, and not the line.
        if self.stop.stopped() || next == Next::Stopped {
            if let Next::Line(line) = next {
                self.crossed = Some(line);
            }
            self.end();
            return Next::Stopped;
        }
        if let Next::Exit { .. } = next {
            self.over = Some(next.clone());
        }
        next
    }

    /// `line` given to its input as it is, when that is still open: whether it was taken.
    pub fn say(&self, line: String) -> bool {
        self.feed.as_ref().is_some_and(|feed| feed.send(line).is_ok())
    }

    /// Its input closed, once what was given is written.
    pub fn close(&mut self) {
        self.feed = None;
    }

    /// Its end asked for, and what it had printed or prints yet, a line at a time: none once it is gone, or at `until`.
    pub fn last(&mut self, until: Instant) -> Option<String> {
        self.end();
        if let Some(line) = self.crossed.take() {
            return Some(line);
        }
        // Looked at before each line: one that left its group and prints on without pause is read no longer either.
        while self.over.is_none() && Instant::now() < until {
            match self.come.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Next::Line(line)) => return Some(line),
                Ok(over @ Next::Exit { .. }) => self.over = Some(over),
                Ok(Next::Stopped | Next::Quiet) => {}
                Err(_) => return None,
            }
        }
        None
    }

    fn end(&mut self) {
        self.feed = None;
        if let Some(tree) = self.tree.take() {
            tree.end();
        }
    }
}

impl Drop for Lines {
    fn drop(&mut self) {
        self.end();
    }
}
