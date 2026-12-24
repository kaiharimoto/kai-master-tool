//! `core/ai/code/PackageHarness.kt`: how a package runs, deterministic (`Math.random` seeded, `Date` fixed) with
//! `ygo.test` beside the World's own prelude, and its arguments handed over as data. A test run's report is data the app
//! reads, never Ai's summary of it. The scripts are run by the World's sandbox, a later slice.
//!
//! Parity lane: `ai-code`.

use crate::json::{self, Element};
use crate::kotlin;

/// `PackageHarness.SEED`.
pub const SEED: i64 = 20_261_201;

fn shim(seed: i64) -> String {
    format!(
        r"
var __seed = {seed} % 2147483648;
{SHIM}"
    )
}

const SHIM: &str = r"Math.random = function () { __seed = (__seed * 1103515245 + 12345) % 2147483648; return __seed / 2147483648; };
(function () { var D = Date; var F = function () { return new D(0); }; F.now = function () { return 0; }; F.UTC = D.UTC; Date = F; })();
var __cases = [];
ygo.test = {
  case: function (name, fn) { __cases.push({ name: String(name), fn: fn }); },
  eq: function (a, b, msg) { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error((msg || 'eq') + ': ' + JSON.stringify(a) + ' is not ' + JSON.stringify(b)); },
  near: function (x, y, tol) { var t = tol === undefined ? 1e-9 : tol; if (!(Math.abs(x - y) <= t)) throw new Error('near: ' + x + ' is not within ' + t + ' of ' + y); },
  throws: function (fn) { var threw = false; try { fn(); } catch (e) { threw = true; } if (!threw) throw new Error('throws: it did not throw'); },
  seeded: function (seed, fn) { var s = __seed; __seed = seed % 2147483648; try { return fn(); } finally { __seed = s; } }
};
";

const REPORT: &str = r"
(function () {
  var out = [];
  for (var i = 0; i < __cases.length; i++) {
    var c = __cases[i];
    try { c.fn(); out.push({ name: c.name, ok: true, err: '' }); }
    catch (e) { out.push({ name: c.name, ok: false, err: String(e && e.message ? e.message : e) }); }
  }
  return out;
})();
";

/// `PackageHarness.tests(main, tests, seed)`: one script whose last value is the report.
#[must_use]
pub fn tests(main: &str, tests: &str, seed: i64) -> String {
    format!("{}\n{main}\n{tests}{REPORT}", shim(seed))
}

/// `PackageHarness.isJson(args)`: whether `args` are what [`run`] hands over: JSON, or nothing for none.
#[must_use]
pub fn is_json(args: &str) -> bool {
    parsed(args).is_some()
}

fn parsed(args: &str) -> Option<Element> {
    json::parse(if kotlin::is_blank(args) { "{}" } else { args }).ok()
}

/// `PackageHarness.run(main, args, seed)`: `main` run once on `args`, its answer as data. The arguments are JSON,
/// checked here and handed over as a string the script parses, never pasted in as code.
#[must_use]
pub fn run(main: &str, args: &str, seed: i64) -> String {
    let call = parsed(args).map_or_else(
        || "throw new Error('its arguments are not JSON');".to_string(),
        |data| {
            let quoted = json::to_text(&Element::string(json::to_text(&data)));
            format!("return main(JSON.parse({quoted}), ygo);")
        },
    );
    format!("{}\n{main}\n(function () {{ {call} }})();", shim(seed))
}
