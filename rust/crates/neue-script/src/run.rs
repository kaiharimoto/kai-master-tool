//! `core/world/JsRuntime.kt`: a world's script, run on a thread of its own.

use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::json::Element;
use neue_core::kotlin;
use neue_core::world::world_api::{self, Shown};
use neue_core::world::world_prelude;
use rquickjs::prelude::Rest;
use rquickjs::{Ctx, Function, Value};

use crate::data::Reader;
use crate::door::{ASKED_BYTES, Door, Host, start};
use crate::engine::{Budget, Ended, Limits, PRELUDE, STACK, Stop, evaluate, shut_in};

/// `JsRuntime.GRACE`: how long after its time a run is waited for before it is given up on.
const GRACE: Duration = Duration::from_secs(2);
/// How long after Stop.
const STOP_GRACE: Duration = Duration::from_millis(500);
const LOOK: Duration = Duration::from_millis(25);

/// What to run.
#[derive(Debug, Clone, Copy)]
pub struct Script<'s> {
    /// The code.
    pub code: &'s str,
    /// The name it goes by in an error.
    pub name: &'s str,
    /// The last value is read as data: a function in it fails the run.
    pub data: bool,
}

/// Who hears a run as it goes, from the script's own thread.
#[derive(Clone)]
pub struct Ears {
    /// Each line that is kept, as it is printed.
    pub line: Arc<dyn Fn(&str) + Send + Sync>,
    /// Every line, past what is kept too.
    pub every_line: Arc<dyn Fn(&str) + Send + Sync>,
    /// Asked as the script runs: whether to stop it.
    pub stop: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl Default for Ears {
    fn default() -> Self {
        Self { line: Arc::new(|_| ()), every_line: Arc::new(|_| ()), stop: Arc::new(|| false) }
    }
}

/// `JsRuntime.Result`, with the boards the run asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    /// It came to its end.
    pub ok: bool,
    /// What it printed, as far as that is kept.
    pub out: String,
    /// Why it did not, in words.
    pub err: String,
    /// How long it took.
    pub ms: u64,
    /// More was printed than is kept.
    pub cut: bool,
    /// The last expression's value, when it had one.
    pub value: Option<String>,
    /// The last value as data, when that was asked for.
    pub data: Option<Element>,
    /// The boards it asked for.
    pub shown: Vec<Shown>,
}

/// What a run printed.
struct Printed {
    most: usize,
    ears: Ears,
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    out: String,
    length: usize,
    cut: bool,
    closed: bool,
}

impl Printed {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn say(&self, text: &str) {
        for line in kotlin::lines(text) {
            self.line(line);
        }
    }

    fn line(&self, line: &str) {
        let mut kept = self.kept();
        if kept.closed {
            return;
        }
        (self.ears.every_line)(line);
        let next = kept.length + kotlin::length(line) + 1;
        if next > self.most {
            if !kept.cut {
                kept.cut = true;
                (self.ears.line)(&format!("\u{2026} (output past {}k characters is not kept)", self.most / 1000));
            }
            return;
        }
        kept.out.push_str(line);
        kept.out.push('\n');
        kept.length = next;
        (self.ears.line)(line);
    }
}

type Came = (Option<String>, Option<Element>);

/// `JsRuntime(limits).run(…)`: runs `script` with `ygo` over `host`. Holds the caller until the script ends, or until it is
/// given up on: what is left of it then is let go, and ends as soon as the engine looks.
#[must_use]
pub fn run(limits: Limits, script: Script<'_>, host: &Host, ears: &Ears) -> Ran {
    let budget = Budget::new(limits, Arc::clone(&ears.stop) as Stop);
    let printed = Arc::new(Printed { most: limits.output, ears: ears.clone(), kept: Mutex::default() });
    let (tell, told) = mpsc::channel();
    let (code, name) = (script.code.to_string(), script.name.to_string());
    let (host, hears, watched) = (Arc::clone(host), Arc::clone(&printed), budget.clone());
    let data = script.data;
    let begun = thread::Builder::new().name("world-js".to_string()).stack_size(STACK).spawn(move || {
        let says = Arc::clone(&hears);
        let door = Door::new(host, world_api::Limits::default(), &[], &watched, move |line| says.say(line));
        let sources = [(name.as_str(), code.as_str())];
        let came = shut_in(&watched, &sources, |ctx| {
            open(ctx, &door, ASKED_BYTES, move |words| hears.say(words))?;
            let mut reader = Reader::new(ctx)?;
            let last: Value = evaluate(ctx, &code, &name)?;
            // What was promised is done before the last value is read.
            Ok(if data { (None, Some(reader.read(&last)?)) } else { (said(&last)?, None) })
        });
        let _ = tell.send((came, door.shown()));
    });
    let answer = begun.map_err(|_| None).and_then(|_| wait(&told, limits, &budget));
    let mut kept = printed.kept();
    // Nothing a run given up on still prints is heard.
    kept.closed = true;
    let ended = |came: Came, err: String, shown| Ran {
        ok: err.is_empty(),
        out: kept.out.clone(),
        err,
        ms: millis(budget.elapsed()),
        cut: kept.cut,
        value: came.0,
        data: came.1,
        shown,
    };
    match answer {
        Ok((Ok(came), shown)) => ended(came, String::new(), shown),
        Ok((Err(fault), shown)) => ended((None, None), fault.words, shown),
        Err(words) => ended((None, None), words.unwrap_or_else(|| "The script failed.".to_string()), Vec::new()),
    }
}

/// Waits for a run's answer to its time and a little past it, or until somebody stops it.
pub(crate) fn wait<T>(told: &mpsc::Receiver<T>, limits: Limits, budget: &Budget) -> Result<T, Option<String>> {
    let last = Duration::from_millis(limits.millis) + GRACE;
    let mut stopped = None;
    loop {
        match told.recv_timeout(LOOK) {
            Ok(answer) => return Ok(answer),
            Err(RecvTimeoutError::Disconnected) => return Err(None),
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = budget.elapsed();
        if stopped.is_none() && budget.stopped() {
            stopped = Some(now);
        }
        if stopped.is_some_and(|at| now > at + STOP_GRACE) {
            budget.let_go.store(true, Ordering::Relaxed);
            return Err(Some("Stopped.".to_string()));
        }
        if now > last {
            budget.let_go.store(true, Ordering::Relaxed);
            let seconds = kotlin::double_to_string(limits.millis as f64 / 1000.0);
            let seconds = seconds.strip_suffix(".0").unwrap_or(&seconds);
            return Err(Some(format!(
                "Stopped: past {seconds} seconds inside one call; it is left to finish on its own."
            )));
        }
    }
}

pub(crate) fn millis(of: Duration) -> u64 {
    u64::try_from(of.as_millis()).unwrap_or(u64::MAX)
}

/// The prelude, over the door and `print`, and nothing else a script could reach the computer by. Of one `print` no more than
/// `most` bytes are copied out of the engine, whose own memory is bounded and the app's is not.
pub(crate) fn open<'js>(ctx: &Ctx<'js>, door: &Door, most: usize, print: impl Fn(&str) + 'js) -> Result<(), Ended> {
    let globals = ctx.globals();
    // A clock beside `Date`, finer than it.
    globals.remove("performance")?;
    globals.set("__ygo", door.function(ctx)?)?;
    let say = move |words: Rest<Value<'js>>| -> rquickjs::Result<()> {
        let mut said = String::new();
        for (i, word) in words.0.iter().enumerate() {
            if i > 0 {
                said.push(' ');
            }
            if said.len() >= most {
                break;
            }
            said.push_str(&start(word, most - said.len())?);
        }
        print(&said);
        Ok(())
    };
    globals.set("__print", Function::new(ctx.clone(), say)?)?;
    evaluate::<()>(ctx, world_prelude::JS, PRELUDE)?;
    Ok(evaluate::<()>(ctx, OURS, PRELUDE)?)
}

/// What this engine needs beside Kotlin's prelude: two guards more, and what older scripts lean on.
const OURS: &str = include_str!("ours.js");

/// The last value, as `Context.toString` says it: nothing for a function, for `undefined` or for `null`.
fn said(last: &Value<'_>) -> Result<Option<String>, Ended> {
    if last.is_undefined() || last.is_null() || last.is_function() {
        return Ok(None);
    }
    let mut left = 2_000;
    // A letter is four bytes at the most.
    let said = start(last, 4 * left)?;
    let first = said.chars().take_while(|c| {
        let fits = c.len_utf16() <= left;
        left = left.saturating_sub(c.len_utf16());
        fits
    });
    Ok(Some(first.collect()))
}
