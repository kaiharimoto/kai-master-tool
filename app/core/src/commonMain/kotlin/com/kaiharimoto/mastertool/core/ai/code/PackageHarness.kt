package com.kaiharimoto.mastertool.core.ai.code

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive

/**
 * How a package runs (W.4a; `W.md` §5.2–5.3, gate 0): deterministic — `Math.random` seeded and `Date` fixed at the epoch,
 * so two equal runs mean something — with `ygo.test` (`case`, `eq`, `near`, `throws`, `seeded`) beside the World's own
 * prelude. A test run's report is data the app reads (`[{name, ok, err}]`), never Ai's summary of it.
 */
object PackageHarness {
    const val SEED = 20261201L

    private fun shim(seed: Long) = """
var __seed = $seed % 2147483648;
Math.random = function () { __seed = (__seed * 1103515245 + 12345) % 2147483648; return __seed / 2147483648; };
(function () { var D = Date; var F = function () { return new D(0); }; F.now = function () { return 0; }; F.UTC = D.UTC; Date = F; })();
var __cases = [];
ygo.test = {
  case: function (name, fn) { __cases.push({ name: String(name), fn: fn }); },
  eq: function (a, b, msg) { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error((msg || 'eq') + ': ' + JSON.stringify(a) + ' is not ' + JSON.stringify(b)); },
  near: function (x, y, tol) { var t = tol === undefined ? 1e-9 : tol; if (!(Math.abs(x - y) <= t)) throw new Error('near: ' + x + ' is not within ' + t + ' of ' + y); },
  throws: function (fn) { var threw = false; try { fn(); } catch (e) { threw = true; } if (!threw) throw new Error('throws: it did not throw'); },
  seeded: function (seed, fn) { var s = __seed; __seed = seed % 2147483648; try { return fn(); } finally { __seed = s; } }
};
"""

    /** The tests of [main] and [tests], as one script whose last value is the report. */
    fun tests(main: String, tests: String, seed: Long = SEED): String = shim(seed) + "\n" + main + "\n" + tests + """
(function () {
  var out = [];
  for (var i = 0; i < __cases.length; i++) {
    var c = __cases[i];
    try { c.fn(); out.push({ name: c.name, ok: true, err: '' }); }
    catch (e) { out.push({ name: c.name, ok: false, err: String(e && e.message ? e.message : e) }); }
  }
  return out;
})();
"""

    /** Whether [args] are what [run] hands over: JSON, or nothing for none. */
    fun isJson(args: String): Boolean = parsed(args) != null

    private fun parsed(args: String) = runCatching { Json.parseToJsonElement(args.ifBlank { "{}" }) }.getOrNull()

    /** [main] run once on [args] (JSON), deterministic: its answer as data. */
    fun run(main: String, args: String, seed: Long = SEED): String {
        // Never pasted in as code (the red team of W.4): arguments are JSON, checked here and handed over as a string literal
        // the script parses — so no argument can return an answer of its own beside main's.
        val parsed = parsed(args)
        val call = if (parsed == null) "throw new Error('its arguments are not JSON');"
        else "return main(JSON.parse(${JsonPrimitive(parsed.toString())}), ygo);"
        return shim(seed) + "\n" + main + "\n(function () { $call })();"
    }
}
