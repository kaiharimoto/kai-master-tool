//! The one door a script has: `__ygo(name, json)`, answered in JSON by the app's own
//! [`WorldApi`](neue_core::world::world_api::WorldApi).

use std::cell::{Cell, RefCell};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::json::{self, Element, Object};
use neue_core::world::world_api::{Limits, Shown, Unanswered, WorldApi, WorldHost};
use rquickjs::convert::Coerced;
use rquickjs::prelude::Opt;
use rquickjs::{Ctx, Error, Exception, Function, Value};
use self_cell::self_cell;

use crate::engine::Budget;

/// The app a script asks, as it stood when the run began: a script's own thread reads it.
pub type Host = Arc<dyn WorldHost + Send + Sync>;

type Api<'h> = WorldApi<'h>;

/// The most a script hands the door at once, in bytes: a sample as long as `WorldApi` takes one, two numbers written out in
/// full, and room over. What is past it is refused before anything of it is copied out of the engine, whose own memory is
/// bounded and the app's is not.
pub const ASKED_BYTES: usize = 48 * 1024 * 1024;
/// The most parts of it: two samples of a million, and room over.
pub const ASKED_PARTS: usize = 2_200_000;

self_cell!(
    struct Asked {
        owner: Host,
        #[not_covariant]
        dependent: Api,
    }
);

/// A run's door, held by the engine's two functions and by the run.
#[derive(Clone)]
pub(crate) struct Door {
    asked: Rc<RefCell<Asked>>,
    refused: &'static [&'static str],
    budget: Budget,
    /// How many bytes of boards were asked for so far: what is shown is kept until the run is over.
    boards: Rc<Cell<usize>>,
}

impl Door {
    /// A door on `host` for a run with `budget`; `print` hears an instrument's lines, and a name in `refused` is no app's to
    /// call.
    pub(crate) fn new(
        host: Host,
        limits: Limits,
        refused: &'static [&'static str],
        budget: &Budget,
        print: impl Fn(&str) + 'static,
    ) -> Self {
        let asked = Asked::new(host, |h| WorldApi::new(h.as_ref(), limits, move |line: &str| print(line), fresh_seed));
        Self { asked: Rc::new(RefCell::new(asked)), refused, budget: budget.clone(), boards: Rc::default() }
    }

    /// The boards the run asked for.
    pub(crate) fn shown(&self) -> Vec<Shown> {
        self.asked.borrow_mut().with_dependent_mut(|_, api| std::mem::take(&mut api.shown))
    }

    /// Why what is asked is too much to be read.
    fn too_much(raw: &[u8]) -> Option<String> {
        past(raw, ASKED_BYTES, ASKED_PARTS)
            .map(|most| format!("ygo: that is more than {most} in one call. Hand over less at once."))
    }

    fn ask(&self, name: &str, raw: &str) -> Result<String, String> {
        if self.refused.contains(&name) {
            return Err(format!("an app cannot use ygo.{name}"));
        }
        let args = match json::parse(raw) {
            Ok(Element::Object(args)) => args,
            _ => Object::default(),
        };
        let answered = self.asked.borrow_mut().with_dependent_mut(|_, api| api.call(name, &args));
        answered.map(|answer| json::to_text(&answer)).map_err(|why| match why {
            Unanswered::Said(words) => words,
            Unanswered::Thrown(_) => format!("ygo.{name} failed"),
        })
    }

    /// `__ygo`: JSON text back, or an `Error` the script can catch.
    pub(crate) fn function<'js>(&self, ctx: &Ctx<'js>) -> rquickjs::Result<Function<'js>> {
        let door = self.clone();
        Function::new(ctx.clone(), move |ctx: Ctx<'js>, name: Opt<Value<'js>>, raw: Opt<Value<'js>>| {
            // The engine looks at the clock once in many steps, and a call may be a long one: a run that is over asks nothing more.
            if door.budget.over(0) {
                return Err(said(&ctx, "Stopped."));
            }
            let name = name.0.map_or(Ok(String::new()), |v| start(&v, NAME))?;
            let Some(raw) = raw.0 else { return door.ask(&name, "{}").map_err(|words| said(&ctx, &words)) };
            let raw = raw.get::<Coerced<rquickjs::String>>()?.0.to_cstring()?;
            if let Some(words) = Door::too_much(raw.as_bytes()) {
                return Err(said(&ctx, &words));
            }
            if name == "show" {
                let all = door.boards.get() + raw.len();
                if all > ASKED_BYTES {
                    let most = ASKED_BYTES >> 20;
                    return Err(said(
                        &ctx,
                        &format!("ygo: the boards of a run hold at most {most} MB together. Show less."),
                    ));
                }
                door.boards.set(all);
            }
            // Its own copy in the engine is let go of before anything is asked with it.
            let asked = String::from_utf8_lossy(raw.as_bytes()).into_owned();
            drop(raw);
            door.ask(&name, &asked).map_err(|words| said(&ctx, &words))
        })
    }
}

/// `String(value)`, with half a character written as the mark for one that cannot be read.
pub(crate) fn text(value: &Value<'_>) -> rquickjs::Result<String> {
    value.get::<Coerced<rquickjs::String>>()?.0.to_string_lossy()
}

/// What JSON holds more of than it may, in words: `bytes`, or `parts`.
pub(crate) fn past(raw: &[u8], bytes: usize, parts: usize) -> Option<String> {
    // Every part of JSON but the first comes after one of these. Those in a text count too: no text has a million.
    let has = || raw.iter().filter(|b| matches!(b, b',' | b'[' | b'{')).count();
    if raw.len() > bytes {
        Some(format!("{} MB", bytes >> 20))
    } else if has() > parts {
        Some(format!("{} thousand parts", parts / 1_000))
    } else {
        None
    }
}

/// The start of `text`, `most` bytes of it at the most, no letter cut in two.
pub(crate) fn cut(text: &str, most: usize) -> &str {
    &text[..text.floor_char_boundary(most)]
}

/// The longest name of a call that is read, in bytes.
const NAME: usize = 100;

/// `String(value)` as far as `most` bytes, and never more than those copied out of the engine.
pub(crate) fn start(value: &Value<'_>, most: usize) -> rquickjs::Result<String> {
    let whole = value.get::<Coerced<rquickjs::String>>()?.0.to_cstring()?;
    let bytes = whole.as_bytes();
    // A letter is not cut in two: what follows its first byte begins with the bits 10.
    let end = (0..=most.min(bytes.len())).rev().find(|i| bytes.get(*i).is_none_or(|b| b & 0xC0 != 0x80));
    Ok(String::from_utf8_lossy(&bytes[..end.unwrap_or(0)]).into_owned())
}

/// How many bytes `String(value)` has.
pub(crate) fn bytes_of(value: &Value<'_>) -> rquickjs::Result<usize> {
    Ok(value.get::<Coerced<rquickjs::String>>()?.0.to_cstring()?.len())
}

fn said(ctx: &Ctx<'_>, words: &str) -> Error {
    Exception::throw_message(ctx, words)
}

/// `Random.nextInt(1, Int.MAX_VALUE)`: the seed of a table that names none.
fn fresh_seed() -> i32 {
    let any = RandomState::new().build_hasher().finish();
    i32::try_from(any % u64::from(i32::MAX.unsigned_abs() - 1)).map_or(1, |n| n + 1)
}
