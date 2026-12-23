//! The one door a script has: `__ygo(name, json)`, answered in JSON by the app's own
//! [`WorldApi`](neue_core::world::world_api::WorldApi).

use std::cell::RefCell;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::json::{self, Element, Object};
use neue_core::world::world_api::{Limits, Shown, Unanswered, WorldApi, WorldHost};
use rquickjs::convert::Coerced;
use rquickjs::prelude::Opt;
use rquickjs::{Ctx, Error, Exception, Function, Value};
use self_cell::self_cell;

/// The app a script asks, as it stood when the run began: a script's own thread reads it.
pub type Host = Arc<dyn WorldHost + Send + Sync>;

type Api<'h> = WorldApi<'h>;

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
}

impl Door {
    /// A door on `host`; `print` hears an instrument's lines, and a name in `refused` is no app's to call.
    pub(crate) fn new(
        host: Host,
        limits: Limits,
        refused: &'static [&'static str],
        print: impl Fn(&str) + 'static,
    ) -> Self {
        let asked = Asked::new(host, |h| WorldApi::new(h.as_ref(), limits, move |line: &str| print(line), fresh_seed));
        Self { asked: Rc::new(RefCell::new(asked)), refused }
    }

    /// The boards the run asked for.
    pub(crate) fn shown(&self) -> Vec<Shown> {
        self.asked.borrow_mut().with_dependent_mut(|_, api| std::mem::take(&mut api.shown))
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
            let name = name.0.map_or(Ok(String::new()), |v| text(&v))?;
            let raw = raw.0.map_or(Ok("{}".to_string()), |v| text(&v))?;
            door.ask(&name, &raw).map_err(|words| said(&ctx, &words))
        })
    }
}

/// `String(value)`, with half a character written as the mark for one that cannot be read.
pub(crate) fn text(value: &Value<'_>) -> rquickjs::Result<String> {
    value.get::<Coerced<rquickjs::String>>()?.0.to_string_lossy()
}

fn said(ctx: &Ctx<'_>, words: &str) -> Error {
    Exception::throw_message(ctx, words)
}

/// `Random.nextInt(1, Int.MAX_VALUE)`: the seed of a table that names none.
fn fresh_seed() -> i32 {
    let any = RandomState::new().build_hasher().finish();
    i32::try_from(any % u64::from(i32::MAX.unsigned_abs() - 1)).map_or(1, |n| n + 1)
}
