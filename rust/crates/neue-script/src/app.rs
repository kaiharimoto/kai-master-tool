//! `core/world/apps/JsApp.kt`: an app's three functions run on the World's engine (`docs/world/DESKTOP.md` §8.5, §8.6).
//!
//! Each call has an engine of its own, with the same door and the same prelude as a script's and `ui.*` beside them. The
//! state goes in as JSON and comes out as JSON, and `Math.random` is seeded for the call, so nothing outlives one and a run
//! of events plays again exactly. Kotlin seals one scope every call starts from; here there is nothing to seal, since what
//! an app changes is gone with its engine.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

use neue_core::kotlin;
use neue_core::world::apps::app_codec::{code_problem, state_problem};
use neue_core::world::apps::app_limits::{CALL_STEPS, HEAP_MB, INIT_MS, ON_MS, SHOWS, STRING, VIEW_MS, VIEW_STEPS};
use neue_core::world::apps::app_prelude;
use neue_core::world::apps::app_runner::{AppCall, AppCode, Failed, check};
use neue_core::world::apps::ui_node::UiEvent;
use neue_core::world::apps::ui_tree::{self, UiTree};
use neue_core::world::world_api::{self, Shown};
use rquickjs::{CString, Ctx, Function, Value};

use crate::asked::{Host, Limits};
use crate::door::{Door, cut, past};
use crate::engine::{Budget, Ended, Fault, PRELUDE, STACK, evaluate, shut_in};
use crate::run::{millis, open, wait};

/// `JsApp.CODE_NAME`: the name an app's code runs under, so its errors say `main.js, line 41`.
pub const CODE_NAME: &str = "main.js";
/// Lines an app may print in one call.
const MAX_PRINTED: usize = 200;
/// How much of each is kept, in bytes: what a widget holds of a text.
const LINE_BYTES: usize = STRING;
/// The most of a screen that is read, in bytes and in parts. [`ui_tree`] draws the first few thousand parts of one; a screen far
/// past that is refused before it is copied out of the engine, whose own memory is bounded and the app's is not.
const SCREEN_BYTES: usize = 16 * 1024 * 1024;
const SCREEN_PARTS: usize = 1_000_000;
/// Door calls an app may not make: `use` runs code.
const REFUSED: [&str; 1] = ["file"];

/// `JsApp`.
#[derive(Debug, Default)]
pub struct JsApp {
    stops: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

/// Which of an app's functions, with what it is handed.
enum Call {
    Init,
    View(String),
    On(String, String),
    Migrate(String, i32),
}

struct Asked {
    label: String,
    millis: i64,
    steps: i64,
    seq: i64,
    call: Call,
}

type Answer = (Result<String, Fault>, Vec<Shown>);

impl JsApp {
    /// `init(app)`: the first state.
    pub fn init(&self, app: &AppCode, host: &Host) -> AppCall<String> {
        let asked = Asked { label: "init()".to_string(), millis: INIT_MS, steps: CALL_STEPS, seq: 0, call: Call::Init };
        self.call(app, asked, host)
    }

    /// `view(app, state)`: its screen.
    pub fn view(&self, app: &AppCode, state: &str, host: &Host) -> AppCall<UiTree> {
        let call = Call::View(state.to_string());
        let asked = Asked { label: "view(state)".to_string(), millis: VIEW_MS, steps: VIEW_STEPS, seq: 0, call };
        match self.call(app, asked, host) {
            AppCall::Ok { value, ms, shown, printed } => {
                AppCall::Ok { value: ui_tree::parse(&value), ms, shown, printed }
            }
            AppCall::Failed(f) => AppCall::Failed(f),
        }
    }

    /// `on(app, state, event)`: the next state.
    pub fn on(&self, app: &AppCode, state: &str, event: &UiEvent, host: &Host) -> AppCall<String> {
        let label = format!("on({} {})", event.kind, event.id);
        let Ok(json) = event.json() else { return failed(label, "the event is not JSON") };
        let call = Call::On(state.to_string(), json);
        self.call(app, Asked { label, millis: ON_MS, steps: CALL_STEPS, seq: event.seq, call }, host)
    }

    /// `migrate(app, state, from)`: a state an earlier version kept, read by this one when it says how.
    pub fn migrate(&self, app: &AppCode, state: &str, from: i32, host: &Host) -> AppCall<String> {
        let label = format!("migrate(state, {from})");
        let call = Call::Migrate(state.to_string(), from);
        self.call(app, Asked { label, millis: ON_MS, steps: CALL_STEPS, seq: 0, call }, host)
    }

    /// `check(app)`: a new app tried before anything opens.
    pub fn check(&self, app: &AppCode, host: &Host) -> AppCall<UiTree> {
        check(|| self.init(app, host), |state| self.view(app, state, host))
    }

    /// `stop(slug)`: ends the call under way.
    pub fn stop(&self, slug: &str) {
        if let Some(stop) = self.stops().get(slug) {
            stop.store(true, Ordering::Relaxed);
        }
    }

    fn stops(&self) -> MutexGuard<'_, HashMap<String, Arc<AtomicBool>>> {
        self.stops.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn call(&self, app: &AppCode, asked: Asked, host: &Host) -> AppCall<String> {
        if let Some(why) = code_problem(&app.source) {
            return failed(asked.label, &why);
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.stops().insert(app.slug.clone(), Arc::clone(&stop));
        let limits = Limits {
            steps: asked.steps.unsigned_abs(),
            millis: asked.millis.unsigned_abs(),
            output: 0,
            heap_mb: usize::try_from(HEAP_MB).unwrap_or(128),
        };
        let pressed = Arc::clone(&stop);
        let budget = Budget::new(limits, Arc::new(move || pressed.load(Ordering::Relaxed)));
        let printed: Arc<Mutex<Vec<String>>> = Arc::default();
        let (tell, told) = mpsc::channel::<Answer>();
        let (watched, hears, ours, host) = (budget.clone(), Arc::clone(&printed), app.clone(), Arc::clone(host));
        let Asked { label, seq, call, .. } = asked;
        let begun = thread::Builder::new().name(format!("world-app-{}", app.slug)).stack_size(STACK).spawn(move || {
            let _ = tell.send(answer(&watched, &ours, seq, &call, host, &hears));
        });
        let came = begun.map_err(|_| None).and_then(|_| wait(&told, limits, &budget));
        let ms = i64::try_from(millis(budget.elapsed())).unwrap_or(i64::MAX);
        let mut stops = self.stops();
        if stops.get(&app.slug).is_some_and(|s| Arc::ptr_eq(s, &stop)) {
            stops.remove(&app.slug);
        }
        drop(stops);
        let fail = |error: String, line, stopped| AppCall::Failed(Failed { call: label, error, line, ms, stopped });
        match came {
            Ok((Ok(value), shown)) => AppCall::Ok { value, ms, shown, printed: heard(&printed).clone() },
            Ok((Err(fault), _)) => {
                let first = kotlin::lines(&fault.words).first().copied().unwrap_or_default().to_string();
                let app_s = first.replace("the script called itself", "the app called itself");
                fail(app_s.replace("The script failed", "The app failed"), fault.line, fault.stopped)
            }
            Err(Some(words)) => fail(words, None, true),
            Err(None) => fail("The app did not answer.".to_string(), None, false),
        }
    }
}

fn failed<T>(call: String, why: &str) -> AppCall<T> {
    AppCall::Failed(Failed { call, error: why.to_string(), line: None, ms: 0, stopped: false })
}

fn heard(printed: &Mutex<Vec<String>>) -> MutexGuard<'_, Vec<String>> {
    printed.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One call, on its own thread.
fn answer(
    budget: &Budget,
    app: &AppCode,
    seq: i64,
    call: &Call,
    host: Host,
    printed: &Arc<Mutex<Vec<String>>>,
) -> Answer {
    let keep = |printed: &Arc<Mutex<Vec<String>>>| {
        let printed = Arc::clone(printed);
        move |line: &str| {
            let mut lines = heard(&printed);
            if lines.len() < MAX_PRINTED {
                lines.push(cut(line, LINE_BYTES).to_string());
            }
        }
    };
    let limits = world_api::Limits { shows: SHOWS, ..world_api::Limits::default() };
    let door = Door::new(host, limits, &REFUSED, budget, keep(printed));
    let sources = [(CODE_NAME, app.source.as_str())];
    let came = shut_in(budget, &sources, |ctx| {
        open(ctx, &door, LINE_BYTES, keep(printed))?;
        evaluate::<()>(ctx, app_prelude::JS, "ui")?;
        let globals = ctx.globals();
        let math: Function = globals.get(app_prelude::MATH_FOR)?;
        let math: Value = math.call((app_prelude::seed(app.version, seq),))?;
        globals.set("Math", math)?;
        evaluate::<()>(ctx, &app.source, CODE_NAME)?;
        call.make(ctx)
    });
    (came, door.shown())
}

impl Call {
    fn make(&self, ctx: &Ctx<'_>) -> Result<String, Ended> {
        match self {
            Self::Init => {
                let state: Value = needed(ctx, "init")?.call(())?;
                if state.is_null() || state.is_undefined() {
                    return says("init() returned nothing: return the first state, like { count: 0 }");
                }
                state_out(ctx, state)
            }
            Self::View(state) => {
                let screen: Value = needed(ctx, "view")?.call((ctx.json_parse(state.as_str())?,))?;
                if screen.is_null() || screen.is_undefined() {
                    return says("view(state) returned nothing: return ui.col([...])");
                }
                let Some(raw) = written(ctx, screen)? else { return Ok("null".to_string()) };
                match past(raw.as_bytes(), SCREEN_BYTES, SCREEN_PARTS) {
                    Some(most) => says(format!("the screen is more than {most}. Show less at once.")),
                    None => Ok(String::from_utf8_lossy(raw.as_bytes()).into_owned()),
                }
            }
            Self::On(state, event) => {
                let state = ctx.json_parse(state.as_str())?;
                let event = ctx.json_parse(event.as_str())?;
                let next: Value = needed(ctx, "on")?.call((state.clone(), event))?;
                // An `on` that changed the state in place and forgot to return it: the state it changed is the next one.
                state_out(ctx, or(next, state))
            }
            Self::Migrate(kept, from) => {
                let Some(migrate) = function(ctx, "migrate")? else { return Ok(kept.clone()) };
                let state = ctx.json_parse(kept.as_str())?;
                let next: Value = migrate.call((state.clone(), *from))?;
                state_out(ctx, or(next, state))
            }
        }
    }
}

fn says<T>(words: impl Into<String>) -> Result<T, Ended> {
    Err(Ended::Said(words.into()))
}

fn or<'js>(next: Value<'js>, state: Value<'js>) -> Value<'js> {
    if next.is_null() || next.is_undefined() { state } else { next }
}

/// One of the app's functions, however it was named: `function`, `var`, `let` or `const`.
fn function<'js>(ctx: &Ctx<'js>, name: &str) -> Result<Option<Function<'js>>, Ended> {
    let found: Value = evaluate(ctx, &format!("typeof {name} === 'function' ? {name} : null"), PRELUDE)?;
    Ok(found.into_function())
}

fn needed<'js>(ctx: &Ctx<'js>, name: &str) -> Result<Function<'js>, Ended> {
    match function(ctx, name)? {
        Some(f) => Ok(f),
        None => says(format!("the app has no {name}(): an app defines init(), view(state) and on(state, event)")),
    }
}

/// `value` as JSON, in the engine's own memory still.
fn written<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> Result<Option<CString<'js>>, Ended> {
    Ok(ctx.json_stringify(value)?.map(rquickjs::String::to_cstring).transpose()?)
}

fn state_out<'js>(ctx: &Ctx<'js>, state: Value<'js>) -> Result<String, Ended> {
    let Some(raw) = written(ctx, state)? else {
        return says("the state must be JSON: plain objects, arrays, strings, numbers, true, false and null");
    };
    // Looked at where it is: a state too long is not copied.
    let text = String::from_utf8_lossy(raw.as_bytes());
    match state_problem(&text) {
        Some(why) => says(why),
        None => Ok(text.into_owned()),
    }
}
