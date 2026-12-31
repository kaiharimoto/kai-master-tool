//! What a script and an app's call share: the engine shut in, what stops a run, and an error put into words.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::kotlin;
use rquickjs::context::EvalOptions;
use rquickjs::{Context, Ctx, FromJs, Runtime, Value};

use crate::asked::Limits;
use crate::door::start;
use crate::old;

/// `JsRuntime.STACK`: a script's thread. The engine keeps to half of it, so the app's own answer to a call made at the
/// very bottom of a deep one has room.
/// A call of the engine's takes a half more of it on a 64-bit ARM (a phone) and on any Mac, so there is a half more and a script
/// goes as deep. As Windows' own compiler makes it, one takes over six times as much (4,600 bytes): there it has the most there may be,
/// [`MOST_STACK`], and a script goes about 3,600 calls deep. It is room set aside, and only what a script uses of it is memory.
pub(crate) const STACK: usize = if cfg!(target_env = "msvc") {
    32 * MB
} else if cfg!(any(target_arch = "aarch64", target_os = "macos")) {
    24 * MB
} else {
    16 * MB
};
const SCRIPT_STACK: usize = STACK / 2;
/// `rquickjs` takes a script's most past this for no bound at all (`RawRuntime::set_max_stack_size`): a script that calls itself
/// for ever would then go through the floor of its thread, and take the app with it.
const MOST_STACK: usize = 16 * MB;
const _: () = assert!(SCRIPT_STACK <= MOST_STACK);
const MB: usize = 1024 * 1024;
/// How many of the engine's steps pass between two looks at the clock (`JS_INTERRUPT_COUNTER_INIT`).
const STEPS_A_LOOK: u64 = 10_000;
/// The name the prelude runs under: a mistake it finds is the script's, at the script's own line.
pub(crate) const PRELUDE: &str = "ygo";

/// Asked as a script runs: whether to stop it.
pub(crate) type Stop = Arc<dyn Fn() -> bool + Send + Sync>;

/// `JsRuntime.Budget`: what stops a run, and the words for it.
#[derive(Clone)]
pub(crate) struct Budget {
    limits: Limits,
    started: Instant,
    stop: Stop,
    /// The run was given up on: whatever it still does ends as soon as the engine looks.
    pub(crate) let_go: Arc<AtomicBool>,
    why: Arc<Mutex<Option<String>>>,
}

impl Budget {
    pub(crate) fn new(limits: Limits, stop: Stop) -> Self {
        let (let_go, why) = (Arc::default(), Arc::default());
        Self { limits, started: Instant::now(), stop, let_go, why }
    }

    /// Whether the person, or whoever began the run, wants it ended.
    pub(crate) fn stopped(&self) -> bool {
        (self.stop)()
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// `check(more)`: why to stop now, if there is a reason.
    fn check(&self, steps: u64) -> Option<String> {
        let Limits { steps: most, millis, .. } = self.limits;
        if self.let_go.load(Ordering::Relaxed) || self.stopped() {
            Some("Stopped.".to_string())
        } else if steps > most {
            Some(format!("Stopped: past {} million steps. Fewer trials, or a cheaper loop.", most / 1_000_000))
        } else if self.elapsed() > Duration::from_millis(millis) {
            Some(format!("Stopped: past {} seconds.", millis / 1000))
        } else {
            None
        }
    }

    /// Why the engine was told to stop, when it was.
    pub(crate) fn why(&self) -> Option<String> {
        self.why.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether to go on, `steps` in: what is said the first time it is no is what the run says.
    pub(crate) fn over(&self, steps: u64) -> bool {
        let Some(words) = self.check(steps) else { return false };
        self.why.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(words);
        true
    }

    fn memory(&self) -> String {
        format!("Stopped: past {} MB of memory. Keep less at once.", self.limits.heap_mb)
    }
}

/// How a script went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fault {
    /// What it says, with where.
    pub(crate) words: String,
    /// The line it stands on, when that is in the script and not in what it called.
    pub(crate) line: Option<i32>,
    /// It was stopped, and did not go wrong by itself.
    pub(crate) stopped: bool,
}

impl Fault {
    pub(crate) fn said(words: impl Into<String>) -> Self {
        Self { words: words.into(), line: None, stopped: false }
    }
}

/// Why [`shut_in`]'s body ended early: the engine holds an exception, or the app has words of its own.
pub(crate) enum Ended {
    Thrown,
    Said(String),
}

impl From<rquickjs::Error> for Ended {
    fn from(error: rquickjs::Error) -> Self {
        match error {
            rquickjs::Error::Exception => Self::Thrown,
            other => Self::Said(format!("The script failed: {other}")),
        }
    }
}

/// Runs `body` in an engine of its own, let go of afterwards: nothing a script made is there for the next.
pub(crate) fn shut_in<T>(
    budget: &Budget,
    sources: &Sources<'_>,
    body: impl for<'js> FnOnce(&Ctx<'js>) -> Result<T, Ended>,
) -> Result<T, Fault> {
    let none = || Fault::said("The script failed: no engine could be made for it.");
    let runtime = Runtime::new().map_err(|_| none())?;
    let most = budget.limits.heap_mb * MB;
    runtime.set_memory_limit(most);
    runtime.set_max_stack_size(SCRIPT_STACK);
    let context = Context::full(&runtime).map_err(|_| none())?;
    let (looks, asked) = (budget.clone(), std::cell::Cell::new(0_u64));
    runtime.set_interrupt_handler(Some(Box::new(move || {
        asked.set(asked.get() + 1);
        looks.over(asked.get().saturating_mul(STEPS_A_LOOK))
    })));
    let ended = context.with(|ctx| {
        let out = body(&ctx).and_then(|out| turn_over(&ctx, budget).map(|()| out));
        out.map_err(|ended| match ended {
            Ended::Said(words) => (Some(Fault::said(words)), false),
            Ended::Thrown => read(&ctx, budget, sources),
        })
    });
    ended.map_err(|(fault, nothing_left)| {
        // With no memory left there is none for an error to say so, and the engine throws `null`.
        let full =
            nothing_left && usize::try_from(runtime.memory_usage().malloc_size).is_ok_and(|used| used > most / 2);
        match fault {
            Some(fault) if !full => fault,
            _ => Fault { stopped: true, ..Fault::said(budget.memory()) },
        }
    })
}

/// What was promised is done once the script's own lines are, as Rhino does it. A promise that goes wrong says nothing.
fn turn_over(ctx: &Ctx<'_>, budget: &Budget) -> Result<(), Ended> {
    while ctx.drain_jobs().is_err() && budget.why().is_none() {}
    if budget.why().is_some() { Err(Ended::Thrown) } else { Ok(()) }
}

/// Evaluates `code` as the file `name`, at the top, as a page's script is.
pub(crate) fn evaluate<'js, V: FromJs<'js>>(ctx: &Ctx<'js>, code: &str, name: &str) -> rquickjs::Result<V> {
    let mut options = EvalOptions::default();
    options.strict = false;
    options.filename = Some(name.replace('\0', ""));
    ctx.eval_with_options(code, options)
}

/// The most bytes of an error's own words that are said: a script may throw a text as long as it likes.
const SAID: usize = 4_000;

/// The files a fault may stand in, by the name each ran under: the line of a script that does not read is shown.
pub(crate) type Sources<'s> = [(&'s str, &'s str)];

/// What was thrown, in words; whether it is what the engine throws when no memory is left.
fn read(ctx: &Ctx<'_>, budget: &Budget, sources: &Sources<'_>) -> (Option<Fault>, bool) {
    let thrown = ctx.catch();
    let stopped = |words| (Some(Fault { stopped: true, ..Fault::said(words) }), false);
    if let Some(words) = budget.why() {
        return stopped(words);
    }
    let fault = describe(&thrown, sources);
    // An error whose own words never end is stopped like any other script.
    if let Some(words) = budget.why() {
        return stopped(words);
    }
    let message = thrown.as_exception().and_then(rquickjs::Exception::message);
    match message.as_deref() {
        Some("out of memory") => (None, false),
        Some("Maximum call stack size exceeded") => {
            (Some(Fault { words: "Too deep: the script called itself too many times.".to_string(), ..fault }), false)
        }
        // With no memory left there is none for an error to say so, and the engine throws `null`. By now what the script held
        // is let go of, so how much is in use says little; but one that never throws did not throw it.
        _ if thrown.is_null() && !sources.iter().any(|(_, code)| code.contains("throw")) => (None, false),
        // With room for the error alone it is one of the engine's own that says nothing, or that its words could not be made, whichever it
        // was making (LATER 73): with room for them it always has some.
        Some("" | NO_WORDS) if of_the_engine(&thrown, sources) => {
            // A script that throws may have thrown one that it came by without its name: how much is held tells.
            let throws = sources.iter().any(|(_, code)| code.contains("throw"));
            (throws.then_some(fault), throws)
        }
        _ => (Some(fault), thrown.is_null()),
    }
}

/// What the engine says in an error's place whose own words it had no room for (`JS_MakeError2`).
const NO_WORDS: &str = "Invalid error message";
/// The kinds of error the engine makes by itself.
const KINDS: [&str; 7] =
    ["InternalError", "TypeError", "RangeError", "ReferenceError", "SyntaxError", "EvalError", "URIError"];

/// Whether `thrown`, an error without words, is of a kind the engine makes and no script of `sources` names.
fn of_the_engine(thrown: &Value<'_>, sources: &Sources<'_>) -> bool {
    let kind = thrown.as_object().and_then(|error| error.get::<_, String>("name").ok()).unwrap_or_default();
    KINDS.contains(&kind.as_str()) && !sources.iter().any(|(_, code)| code.contains(&kind) || code.contains(NO_WORDS))
}

/// `JsRuntime.describe(e)`: an error in words, with where: "… x is undefined (sim.js, line 12)". Found by the
/// prelude (a builder's check, the door's answer), where is the script's own line that called it. The line itself is shown
/// when the script does not read, and when the engine does not say what it was that is no function.
fn describe(thrown: &Value<'_>, sources: &Sources<'_>) -> Fault {
    let mut words = start(thrown, SAID).unwrap_or_else(|_| {
        thrown.ctx().catch();
        "an error with no words".to_string()
    });
    if words.len() + 3 >= SAID {
        words.push('\u{2026}');
    }
    if words == "SyntaxError: unexpected token in expression: ''" {
        words = "SyntaxError: the script ends before it is finished".to_string();
    }
    let stack = thrown.as_exception().and_then(rquickjs::Exception::stack).unwrap_or_default();
    let mut places: Vec<Place<'_>> = kotlin::lines(&stack).into_iter().filter_map(place).collect();
    // A text that is no JSON is not a file of the script's: where is the line that asked for it to be read.
    if words.contains(" in JSON at position ") && places.first().is_some_and(|p| p.reading) {
        places.remove(0);
    }
    let at = places.iter().find(|p| p.file != PRELUDE);
    let line = at.filter(|p| places.first() == Some(*p)).map(|p| p.line);
    let shown = at.and_then(|p| {
        let code = sources.iter().find(|(name, _)| *name == p.file)?.1;
        let row = kotlin::lines(code).get(usize::try_from(p.line).ok()?.checked_sub(1)?).copied()?;
        Some(kotlin::trim(row)).filter(|row| !row.is_empty())
    });
    let nameless = words == "TypeError: not a function";
    if let Some(Place { file, line, .. }) = at {
        words.push_str(&format!(" ({}, line {line})", if *file == EVALUATED { "eval code" } else { file }));
    }
    if let Some(row) = shown.filter(|_| nameless || at.is_some_and(|p| p.reading)) {
        words.push_str(&format!("\n  {row}"));
    }
    if let Some(hint) = shown.and_then(|row| old::hint(row, &words)) {
        words.push_str(&format!("\n{hint}"));
    }
    // Where it says it stands is the script's to write as well, as long as it likes.
    if let Some((end, _)) = words.char_indices().nth(2 * SAID) {
        words.truncate(end);
        words.push('\u{2026}');
    }
    Fault { words, line, stopped: false }
}

/// What the engine calls code handed to `eval`, `ygo.use`'s too.
const EVALUATED: &str = "<input>";

/// One row of an error's stack.
#[derive(Debug, PartialEq, Eq)]
struct Place<'s> {
    file: &'s str,
    line: i32,
    /// The code was being read there, and not run.
    reading: bool,
}

/// `    at go (sim.js:12:5)`, or `    at sim.js:12:5` where the code does not read; none for the engine's own functions.
fn place(row: &str) -> Option<Place<'_>> {
    let row = kotlin::trim(row).strip_prefix("at ")?;
    let run = row.strip_suffix(')').and_then(|r| r.rsplit_once('(')).map(|(_, inside)| inside);
    let (rest, column) = run.unwrap_or(row).rsplit_once(':')?;
    let (file, line) = rest.rsplit_once(':')?;
    column.parse::<u32>().ok()?;
    Some(Place { file, line: line.parse().ok()?, reading: run.is_none() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn never() -> Stop {
        Arc::new(|| false)
    }

    #[test]
    fn a_script_has_so_much_and_no_more_when_nobody_says_otherwise() {
        let most = Limits { steps: 4_000_000_000, millis: 30_000, output: 64_000, heap_mb: 256 };
        assert_eq!(Limits::default(), most);
        let here = if cfg!(target_env = "msvc") {
            (33_554_432, 16_777_216)
        } else if cfg!(any(target_arch = "aarch64", target_os = "macos")) {
            (25_165_824, 12_582_912)
        } else {
            (16_777_216, 8_388_608)
        };
        assert_eq!((STACK, SCRIPT_STACK), here);
    }

    #[test]
    fn a_run_goes_on_to_its_last_step_and_not_one_past_it() {
        let budget = Budget::new(Limits { steps: 5_000_000, ..Limits::default() }, never());
        assert!(!budget.over(5_000_000));
        assert_eq!(budget.why(), None);
        assert!(budget.over(5_000_001));
        let words = "Stopped: past 5 million steps. Fewer trials, or a cheaper loop.";
        assert_eq!(budget.why().as_deref(), Some(words));
        // What stopped it first is what is said, whatever comes after.
        budget.let_go.store(true, Ordering::Relaxed);
        assert!(budget.over(0));
        assert_eq!(budget.why().as_deref(), Some(words));
    }

    #[test]
    fn time_a_stop_and_being_given_up_on_each_end_it_alone() {
        let late = Budget {
            started: Instant::now().checked_sub(Duration::from_secs(9)).expect("the machine has been on that long"),
            ..Budget::new(Limits { millis: 8_000, ..Limits::default() }, never())
        };
        assert_eq!(late.check(0).as_deref(), Some("Stopped: past 8 seconds."));
        let pressed = Budget::new(Limits::default(), Arc::new(|| true));
        assert_eq!(pressed.check(0).as_deref(), Some("Stopped."));
        let dropped = Budget::new(Limits::default(), never());
        assert_eq!(dropped.check(0), None);
        dropped.let_go.store(true, Ordering::Relaxed);
        assert_eq!(dropped.check(0).as_deref(), Some("Stopped."));
        // Whoever holds the run holds the same one as the thread it is on.
        assert_eq!(dropped.clone().check(0).as_deref(), Some("Stopped."));
    }

    /// What a script `said` to be `code` is told of `thrown`, which stands in the place of an error the engine made as its memory ended: when
    /// that comes hangs on the last few bytes, and nobody has met it by trying.
    fn told(thrown: &str, code: &str, held: &str) -> String {
        let limits = Limits { heap_mb: 4, ..Limits::default() };
        let budget = Budget::new(limits, never());
        let made = format!("{held}; throw ({thrown})");
        let sources = [("main.js", code)];
        let ended = shut_in(&budget, &sources, |ctx| Ok(evaluate::<Value<'_>>(ctx, &made, "main.js").map(drop)?));
        ended.expect_err("it throws").words
    }

    #[test]
    fn an_error_the_engine_had_no_room_to_put_into_words_is_the_end_of_memory() {
        let memory = "Stopped: past 4 MB of memory. Keep less at once.";
        for kind in KINDS {
            for thrown in [format!("new {kind}()"), format!("new {kind}('{NO_WORDS}')")] {
                assert_eq!(told(&thrown, "a.b.c", ""), memory, "{thrown}");
                // It threw something, and holds next to nothing: that is its own, however it came by it.
                let own = told(&thrown, "throw a.b.c", "");
                assert!(own.starts_with(kind) && !own.contains("memory"), "{own}");
                assert_eq!(told(&thrown, "throw a.b.c", "var held = new Uint8Array(3000000)"), memory, "{thrown}");
                // Named by the script it is the script's.
                let own = told(&thrown, &format!("new {kind}()"), "");
                assert!(own.starts_with(kind), "{own}");
            }
            let said = told(&format!("new {kind}('no such card')"), "a.b.c", "");
            assert!(said.starts_with(&format!("{kind}: no such card")), "{said}");
        }
        // One of a script's own kind, and one of no kind.
        for thrown in ["new Error()", "Object.assign(new Error(), { name: 'Lantern' })"] {
            assert!(!told(thrown, "a.b.c", "").contains("memory"), "{thrown}");
        }
    }
}
