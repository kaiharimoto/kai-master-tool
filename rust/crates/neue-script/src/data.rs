//! `core/world/JsData.kt`: a script's value as **data**, read from the engine's own objects and never through
//! `JSON.stringify`, which drops a function in silence and which a script could replace. Only plain objects, arrays,
//! words, finite numbers, true, false and null pass. Anything else is refused with where it lies
//! ("effects[0].does[1].op"), so a script builds data and never hides code in it.

use neue_core::json::{Element, Object as Tree};
use neue_core::kotlin;
use rquickjs::object::Filter;
use rquickjs::{Array, Atom, Ctx, Function, Object, Value};

use crate::door::text;
use crate::engine::{Ended, PRELUDE, evaluate};

const DEPTH: usize = 48;
const NODES: usize = 50_000;

/// What an object is, and one of its properties read without running anything of the script's: made before the script's
/// first line, so it cannot have changed what these stand on.
const LOOK: &str = r"
(function () {
  var un = Function.prototype.bind.bind(Function.prototype.call);
  var own = Object.getOwnPropertyDescriptor, has = un(Object.prototype.hasOwnProperty);
  var typed = un(own(Object.getPrototypeOf(Uint8Array.prototype), Symbol.toStringTag).get);
  var kinds = [
    ['Date', un(Date.prototype.getTime)], ['RegExp', un(own(RegExp.prototype, 'source').get)],
    ['Map', un(own(Map.prototype, 'size').get)], ['Set', un(own(Set.prototype, 'size').get)],
    ['WeakMap', un(WeakMap.prototype.has)], ['WeakSet', un(WeakSet.prototype.has)],
    ['Number', un(Number.prototype.valueOf)], ['String', un(String.prototype.valueOf)],
    ['Boolean', un(Boolean.prototype.valueOf)], ['Symbol', un(Symbol.prototype.valueOf)],
    ['BigInt', un(BigInt.prototype.valueOf)],
    ['ArrayBuffer', un(own(ArrayBuffer.prototype, 'byteLength').get)], ['DataView', un(own(DataView.prototype, 'buffer').get)]
  ];
  var tag = un(Object.prototype.toString);
  return {
    kind: function (o) {
      for (var i = 0; i < kinds.length; i++) {
        try { kinds[i][1](o); if (kinds[i][0] !== 'RegExp' || o !== RegExp.prototype) return kinds[i][0]; } catch (e) {}
      }
      return typed(o) || (tag(o) === '[object Arguments]' ? 'Arguments' : '');
    },
    code: function (o, k) { var d = own(o, k); return !!d && (has(d, 'get') || has(d, 'set')); },
    at: function (o, k) { return own(o, k); }
  };
})()
";

/// `JsData.json`'s reader.
pub(crate) struct Reader<'js> {
    kind: Function<'js>,
    code: Function<'js>,
    nodes: usize,
    open: Vec<Object<'js>>,
}

type Read = Result<Element, Ended>;

fn refuse<T>(words: impl Into<String>) -> Result<T, Ended> {
    Err(Ended::Said(words.into()))
}

fn other<T>(kind: &str, at: &str) -> Result<T, Ended> {
    refuse(format!("{kind} at {at}: only plain objects, arrays, words, numbers and true/false are data."))
}

fn or_top(path: &str) -> &str {
    if path.is_empty() { "the top" } else { path }
}

impl<'js> Reader<'js> {
    /// Made before the script runs.
    pub(crate) fn new(ctx: &Ctx<'js>) -> rquickjs::Result<Self> {
        let look: Object = evaluate(ctx, LOOK, PRELUDE)?;
        Ok(Self { kind: look.get("kind")?, code: look.get("code")?, nodes: 0, open: Vec::new() })
    }

    /// `json(value)`.
    pub(crate) fn read(&mut self, value: &Value<'js>) -> Read {
        self.walk(value, "", 0)
    }

    fn walk(&mut self, value: &Value<'js>, path: &str, depth: usize) -> Read {
        self.nodes += 1;
        if self.nodes > NODES {
            return refuse(format!("The value holds more than {}k parts.", NODES / 1000));
        }
        let at = or_top(path);
        if depth > DEPTH {
            return refuse(format!("The value nests deeper than {DEPTH} at {at}."));
        }
        if value.is_null() || value.is_undefined() {
            Ok(Element::Null)
        } else if value.is_function() {
            refuse(format!(
                "A function at {at}: an effect is built as data, never code. Call the builder, do not pass it."
            ))
        } else if value.is_string() {
            Ok(Element::string(text(value)?))
        } else if let Some(yes) = value.as_bool() {
            Ok(Element::literal(yes.to_string()))
        } else if value.is_number() || value.is_big_int() {
            number(value, at)
        } else if let Some(list) = value.as_array() {
            self.list(list, path, depth)
        } else if let Some(object) = value.as_object() {
            self.object(object, path, depth)
        } else {
            other(if value.is_symbol() { "Symbol" } else { value.type_name() }, at)
        }
    }

    fn enter(&mut self, object: &Object<'js>, at: &str) -> Result<(), Ended> {
        if self.open.iter().any(|o| o == object) {
            return refuse(format!("A cycle at {at}: the value refers back to itself."));
        }
        self.open.push(object.clone());
        Ok(())
    }

    fn list(&mut self, list: &Array<'js>, path: &str, depth: usize) -> Read {
        let at = or_top(path);
        self.enter(list.as_object(), at)?;
        let n = list.len();
        if n > NODES {
            return refuse(format!("An array of {n} at {at}."));
        }
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let there = format!("{path}[{i}]");
            if !list.as_object().contains_key(u32::try_from(i).unwrap_or(u32::MAX))? {
                return refuse(format!("UniqueTag at {there}: not data."));
            }
            out.push(self.walk(&list.get(i)?, &there, depth + 1)?);
        }
        self.open.pop();
        Ok(Element::Array(out))
    }

    fn object(&mut self, object: &Object<'js>, path: &str, depth: usize) -> Read {
        let at = or_top(path);
        let kind: String = if object.is_proxy() {
            "Proxy".to_string()
        } else if object.is_error() {
            "Error".to_string()
        } else if object.is_promise() {
            "Promise".to_string()
        } else {
            self.kind.call((object.clone(),))?
        };
        if !kind.is_empty() {
            return other(&kind, at);
        }
        self.enter(object, at)?;
        let mut out = Tree::default();
        for key in object.own_keys::<Atom>(Filter::new().string().enum_only()) {
            let key = key?;
            let named = key.to_value()?;
            let name = text(&named)?;
            let there = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
            if self.code.call((object.clone(), named))? {
                return refuse(format!("A getter at {there}: an effect is built as data, never code."));
            }
            let item: Value = object.get(key)?;
            if !item.is_undefined() {
                out.put(&name, self.walk(&item, &there, depth + 1)?);
            }
        }
        self.open.pop();
        Ok(Element::Object(out))
    }
}

/// A number as Kotlin writes it: whole ones below 10^15 as a `Long`.
fn number(value: &Value<'_>, at: &str) -> Read {
    let n = value.as_number().or_else(|| text(value).ok().and_then(|t| t.parse().ok())).unwrap_or(f64::NAN);
    let written = kotlin::double_to_string(n);
    if !n.is_finite() {
        return refuse(format!("{written} at {at}: a number must be finite."));
    }
    #[allow(clippy::float_cmp)] // Whole, or not.
    let whole = n == n.floor() && n.abs() < 1e15;
    Ok(Element::literal(if whole { format!("{}", n as i64) } else { written }))
}
