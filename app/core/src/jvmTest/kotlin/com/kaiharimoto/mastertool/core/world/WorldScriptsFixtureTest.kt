package com.kaiharimoto.mastertool.core.world

import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckEntry
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * What Rhino answers to made-up scripts, for the engine the Rust rewrite runs a world's scripts on (`docs/rust/R7.md`,
 * R7.6b): `fixtures/world/scripts.json`, read by `rust/crates/neue-script/tests/scripts.rs`, which lists every answer of
 * its own engine that differs. `NEUE_PARITY_WRITE=1` writes the file; otherwise it has to be what Kotlin answers now.
 */
class WorldScriptsFixtureTest {
    private class Script(val name: String, val code: String, val data: Boolean = false)

    private val cards = listOf(
        Card(CardId(900000001), "Paper Lantern", "Effect Monster", "effect", "Add 1 card.", atk = 1200, def = 800, level = 4),
        Card(CardId(900000002), "Ink Stone", "Normal Monster", "normal", ""),
        Card(CardId(900000003), "Folded Note", "Spell Card", "spell", "Draw 1 card."),
    )
    private val deck = DeckEntry("d1", "Paper", Deck(main = List(3) { CardId(900000001) } + List(34) { CardId(900000002) } + List(3) { CardId(900000003) }), 0, 0)
    private val host = object : WorldHost {
        override fun cardById(id: Int) = cards.firstOrNull { it.id.value == id }
        override fun cardNamed(name: String) = cards.firstOrNull { it.name.equals(name, ignoreCase = true) }
        override fun search(query: String, limit: Int) = cards.filter { query.lowercase() in it.name.lowercase() }.take(limit)
        override fun deck(id: String?) = if (id == null || id == "d1") deck else null
        override fun decks() = listOf(deck)
        override fun groups(deckId: String) = mapOf("Starters" to listOf(900000001))
        override fun file(path: String) = when (path) {
            "lib/twice.js" -> "var twice = function (x) { return 2 * x; }; ({ twice: twice })"
            "lib/broken.js" -> "var a = 1;\nnope();"
            else -> null
        }
    }

    private val scripts = listOf(
        // What a run says back.
        Script("last-number", "1 + 1"),
        Script("last-of-several", "1; 'two'; 3.5"),
        Script("last-var", "var x = 5;"),
        Script("last-after-var", "7; var x = 5;"),
        Script("last-in-block", "if (true) { 'inside'; } else { 'outside'; }"),
        Script("last-in-loop", "for (var i = 0; i < 3; i++) { i * 10; }"),
        Script("last-function", "(function () { return 1; })"),
        Script("last-named-function", "function f() { return 1; }"),
        Script("last-null", "null"),
        Script("last-array", "[1, [2, 3], null, undefined, 'x']"),
        Script("last-object", "({ a: 1 })"),
        Script("last-date", "new Date(0).toISOString()"),
        Script("last-regexp", "/a+b/gi"),
        Script("last-error", "new TypeError('soft')"),
        Script("last-long", "new Array(3001).join('x')"),
        Script("last-try", "try { 1; } finally { 2; }"),
        Script("last-switch", "switch (2) { case 1: 'one'; break; case 2: 'two'; break; }"),
        // Printing.
        Script("print-kinds", "print('a', 1, 1.5, true, null, undefined, [1, 'b'], { k: [1] }, function () {}.length)"),
        Script("print-lines", "print('one\\ntwo\\r\\nthree'); print(''); print('end\\n');"),
        Script("print-numbers", "print(0, -0, 1e21, 1e-7, 123456789012345680000, 0.1 + 0.2, 1 / 3, 1 / 0, -1 / 0, 0 / 0, 5e-324, 1.7976931348623157e308)"),
        Script("print-table", "console.table([{ a: 1 }, { a: 2 }]); console.log('l'); console.error('e');"),
        Script("print-nothing", "print()"),
        // Numbers.
        Script("number-text", "[(1234.5678).toFixed(2), (0.000001234).toString(), (255).toString(16), (0.5).toString(2), (1e21).toFixed(2), (123.456).toPrecision(4), (0.00001).toPrecision(1), (12345).toExponential(2), (1.005).toFixed(2), (2.5).toFixed(0), (-1.5).toFixed(0)].join(' ')"),
        Script("number-parse", "[parseInt('12px'), parseInt('0x1f'), parseInt('010'), parseFloat('3.14abc'), Number(''), Number(' 12 '), Number('1e3'), Number('0b101'), +'x', parseInt('z', 36)].join(' ')"),
        Script("number-bits", "[1 << 31, 1 >>> 0, -1 >>> 0, 5 & 3, 5 | 3, 5 ^ 3, ~5, 1e10 | 0, -7 % 3, 7 % -3, Math.imul(0xffffffff, 5)].join(' ')"),
        Script("number-legacy-octal", "010 + 1"),
        Script("math", "[Math.max(), Math.min(), Math.round(-0.5), Math.round(2.5), Math.sign(-3), Math.trunc(-4.7), Math.cbrt(27), Math.hypot(3, 4), Math.log2(8), Math.log10(1000), Math.clz32(1), Math.fround(5.5)].join(' ')"),
        // Text.
        Script("text-methods", "['abc'.substr(-2, 1), 'abc'.slice(-2), 'a-b-c'.split('-', 2).length, 'abc'.charAt(9) === '', 'aXbX'.replace('X', '\$&\$&'), ' x '.trim() + '|', 'abc'.includes('b'), 'abc'.startsWith('b', 1), 'ab'.repeat(2), 'x'.padStart(3, 'ab')].join(' ')"),
        Script("text-unicode", "var s = 'caf\\u00e9 \\ud83c\\udccf \\u0130\\u00df'; [s.length, s.toUpperCase(), s.toLowerCase().length, s.codePointAt(5), encodeURIComponent(s), escape('\\u00e9 \\u4e00')].join(' ')"),
        Script("text-half-pair", "JSON.stringify('\\ud83c').length + ' ' + '\\ud83c'.length"),
        Script("text-template", "var n = 3; `n is \${n + 1}`"),
        Script("text-compare", "['b', 'a', 'B', '\\u00e9', 'e'].sort().join('') + ' ' + ['b', 'a', 'C'].sort(function (a, b) { return a.localeCompare(b); }).join('')"),
        Script("text-html", "'x'.bold() + 'y'.link('z')"),
        // Regular expressions.
        Script("regexp-exec", "var m = /(\\d+)-(\\w)?/.exec('ab 12-c 3-'); [m.index, m[1], m[2], /x(y)?/.exec('x')[1] === undefined].join(' ')"),
        Script("regexp-replace", "'2026-12-23'.replace(/(\\d+)-(\\d+)-(\\d+)/, '\$3.\$2.\$1') + ' ' + 'aaa'.replace(/a/g, function (m, i) { return i; }) + ' ' + 'a1b22'.match(/\\d+/g).join()"),
        Script("regexp-flags", "['a\\nb'.match(/^b/m) !== null, /A/i.test('a'), /a.b/.test('a\\nb'), 'a,b;c'.split(/[,;]/).length, /(?=b)b/.test('ab'), /\\bcat\\b/.test('a cat')].join(' ')"),
        Script("regexp-last-index", "var r = /a/g; r.test('aa'); var a = r.lastIndex; r.test('aa'); r.test('aa'); a + ' ' + r.lastIndex"),
        Script("regexp-newer", "try { new RegExp('(?<=a)b').test('ab') + ' ' + new RegExp('(?<y>\\\\d+)').exec('7').groups.y; } catch (e) { e.name; }"),
        // Sorting and arrays.
        Script("sort-default", "[10, 9, 1, 100, undefined, 2].sort().join()"),
        Script("sort-stable", "var a = []; for (var i = 0; i < 40; i++) a.push({ k: i % 3, i: i }); a.sort(function (x, y) { return x.k - y.k; }).map(function (x) { return x.i; }).join()"),
        Script("sort-true-false", "[3, 1, 2].sort(function (a, b) { return a > b; }).join()"),
        Script("array-methods", "var a = [1, 2, 3, 4]; [a.splice(1, 2).join('+'), a.join('+'), a.reduce(function (x, y) { return x + y; }), a.indexOf(4), a.concat([5], 6).length, a.reverse().join(), Array.isArray(a), a.map(String).join('|'), a.some(function (x) { return x > 3; }), a.find(function (x) { return x < 2; })].join(' ')"),
        Script("array-holes", "var a = [1, , 3]; a[5] = 6; [a.length, 1 in a, a.join('-'), Object.keys(a).join(), JSON.stringify(a)].join(' ')"),
        Script("array-length", "var a = [1, 2, 3]; a.length = 1; a[3] = 4; a.length + ' ' + JSON.stringify(a)"),
        Script("typed-arrays", "var u = new Uint8Array(4); u[0] = 257; u[1] = -1; u[9] = 5; var f = new Float32Array([0.1, 2]); [u[0], u[1], u[9], u.length, f[0], new Int16Array(u.buffer).length, new DataView(u.buffer).getUint16(0)].join(' ')"),
        // Objects.
        Script("json", "JSON.stringify({ b: 1, a: [undefined, function () {}, NaN, -0, 'q\"\\n\\u2028'], d: new Date(0), n: null, u: undefined }) + JSON.stringify([1, { a: 2 }], null, 2) + JSON.stringify({ a: 1, b: 2 }, ['b']) + JSON.parse('[1,{\"a\":2}]', function (k, v) { return typeof v === 'number' ? v + 1 : v; })[1].a"),
        Script("key-order", "var o = { b: 1, 10: 2, a: 3, 2: 4 }; o.c = 5; delete o.b; o.b = 6; var k = []; for (var x in o) k.push(x); k.join() + ' ' + Object.keys(o).join()"),
        Script("getters", "var o = { get x() { return this.y * 2; }, set x(v) { this.y = v; }, y: 2 }; var a = o.x; o.x = 5; a + ' ' + o.x + ' ' + typeof Object.getOwnPropertyDescriptor(o, 'x').get"),
        Script("prototypes", "function P(n) { this.n = n; } P.prototype.say = function () { return 'p' + this.n; }; function Q() { P.call(this, 2); } Q.prototype = Object.create(P.prototype); var q = new Q(); [q.say(), q instanceof P, q.hasOwnProperty('say'), P.name, P.length, Object.prototype.toString.call(q)].join(' ')"),
        Script("frozen", "var o = Object.freeze({ a: 1 }); o.a = 2; o.b = 3; delete o.a; JSON.stringify(o) + Object.isFrozen(o)"),
        Script("frozen-strict", "'use strict'; var o = Object.freeze({ a: 1 }); try { o.a = 2; 'quiet'; } catch (e) { e.name; }"),
        Script("map-and-set", "var m = new Map(); m.set('a', 1); m.set(NaN, 2); var s = new Set([1, 1, 2]); var seen = []; m.forEach(function (v, k) { seen.push(String(k) + v); }); [m.size, m.get(NaN), s.size, s.has(2), seen.join()].join(' ')"),
        Script("symbols", "var s = Symbol('q'); var o = {}; o[s] = 1; Object.keys(o).length + ' ' + s.toString() + ' ' + typeof s"),
        // The language.
        Script("closures", "function counter() { var n = 0; return function () { return ++n; }; } var a = counter(), b = counter(); a(); a(); a() + ' ' + b()"),
        Script("closures-var-loop", "var f = []; for (var i = 0; i < 3; i++) f.push(function () { return i; }); f.map(function (g) { return g(); }).join()"),
        Script("closures-let-loop", "var f = []; for (let i = 0; i < 3; i++) f.push(function () { return i; }); f.map(function (g) { return g(); }).join()"),
        Script("hoisting", "var r = typeof later + ' ' + early(); var later = 1; function early() { return 'up'; } r"),
        Script("function-in-block", "var a = typeof g; if (true) { function g() { return 1; } } a + ' ' + typeof g"),
        Script("labels", "var n = 0; outer: for (var i = 0; i < 5; i++) { for (var j = 0; j < 5; j++) { if (j === 3) continue outer; if (i === 3) break outer; n++; } } n"),
        Script("with", "var o = { a: 1 }; with (o) { a = 5; var b = a + 1; } o.a + ' ' + b"),
        Script("eval", "var x = 1; function f() { var x = 2; return eval('x + 1') + ' ' + (0, eval)('x + 1'); } f()"),
        Script("function-constructor", "new Function('a', 'b', 'return a * b')(6, 7)"),
        Script("arguments", "function f(a) { arguments[0] = 9; return a + ' ' + arguments.length; } f(1, 2)"),
        Script("sloppy-global", "function f() { leaked = 3; return this === undefined; } f() + ' ' + leaked + ' ' + typeof this"),
        Script("comma-and-void", "var a = (1, 2); [a, void 0, typeof nothing, !!'', 1 + '1', '3' - 1, [] + {}, null == undefined, null === undefined].join(' ')"),
        Script("const-kept", "const c = 1; c + 1"),
        Script("const-changed", "const c = 1; try { c = 2; } catch (e) { print(e.name); } c"),
        Script("let-scope", "let a = 1; { let a = 2; } a"),
        Script("arrows", "[1, 2, 3].map(x => x * 2).join() + ' ' + (() => 4)()"),
        Script("destructuring", "var [a, b] = [1, 2]; var { c, d } = { c: 3, d: 4 }; [a, b, c, d].join()"),
        Script("for-of", "var s = 0; for (var x of [1, 2, 3]) s += x; s"),
        Script("generators", "function* g() { yield 1; yield 2; } var s = ''; for (var x of g()) s += x; s"),
        Script("exceptions", "function f() { try { throw new Error('a'); } catch (e) { return e.message; } finally { print('f'); } } f() + ' ' + (new RangeError('r')).toString() + ' ' + (new Error('m') instanceof Error)"),
        Script("promise", "var seen = []; Promise.resolve(1).then(function (v) { print('then ' + v); }); print('first');"),
        Script("dates", "var d = new Date(Date.UTC(2026, 11, 23, 10, 5, 7, 9)); [d.toISOString(), d.getTime(), d.getUTCDay(), Date.parse('2026-12-23T10:05:07.009Z'), Date.parse('2026-12-23'), JSON.stringify(d), isNaN(new Date('x').getTime()), new Date(Date.UTC(2026, 0, 31 + 29)).toISOString(), d.toUTCString()].join(' ')"),
        // What Rhino keeps from older JavaScript.
        Script("old-for-each", "var s = 0; for each (var x in [1, 2, 3]) s += x; s"),
        Script("old-expression-closure", "function twice(x) x * 2; twice(4)"),
        Script("old-to-source", "({ a: 1, b: 'x' }).toSource()"),
        Script("old-uneval", "uneval([1, 'a'])"),
        Script("old-array-statics", "Array.map([1, 2], function (x) { return x + 1; }).join()"),
        Script("old-conditional-catch", "try { throw 5; } catch (e if e === 5) { 'five'; }"),
        Script("old-comprehension", "[for (x of [1, 2, 3]) x * 2].join()"),
        Script("old-let-expression", "let (x = 2) { x * 2; }"),
        Script("old-get-year", "new Date(Date.UTC(2026, 5, 5)).getYear()"),
        Script("old-proto", "var o = { __proto__: { a: 1 } }; o.a + ' ' + (o.__proto__ === Object.getPrototypeOf(o))"),
        Script("old-xml", "var x = <a><b>1</b></a>; x.b.toString()"),
        Script("old-caller", "function f() { return typeof f.arguments + ' ' + f.arity; } f(1)"),
        Script("old-watch", "typeof Object.prototype.__defineGetter__ + ' ' + typeof Object.prototype.watch + ' ' + typeof StopIteration + ' ' + typeof Iterator"),
        Script("old-error-place", "try { nope(); } catch (e) { [e.lineNumber, e.fileName, typeof e.stack].join(' '); }"),
        // What goes wrong, and where it says it did.
        Script("error-undefined-name", "var a = 1;\nvar b = nope + 1;"),
        Script("error-not-a-function", "var o = {};\n\no.go();"),
        Script("error-null-property", "var o = null;\no.a;"),
        Script("error-undefined-property", "var o = {};\no.a.b;"),
        Script("error-thrown", "function f() {\n  throw new Error('mine');\n}\nf();"),
        Script("error-thrown-made-before", "var e = new Error('early');\nvar x = 1;\nthrow e;"),
        Script("error-thrown-words", "var x = 1;\nthrow 'just words';"),
        Script("error-thrown-object", "throw { code: 5 };"),
        Script("error-syntax", "var a = 1;\nvar b = ;\n"),
        Script("error-syntax-unclosed", "function f() {\n  return 1;\n"),
        Script("error-syntax-text", "var s = 'open;\n1;"),
        Script("error-in-eval", "var x = 1;\neval('var y = ;');"),
        Script("error-range", "new Array(-1)"),
        Script("error-regexp", "new RegExp('(')"),
        Script("error-json", "JSON.parse('{a:1}')"),
        Script("error-from-the-door", "var x = 1;\nygo.comb(-1, 2);"),
        Script("error-from-the-door-caught", "try { ygo.comb(-1, 2); } catch (e) { e.name + ': ' + e.message; }"),
        Script("error-from-a-guard", "var x = 1;\n'x'.repeat(6000000);"),
        Script("error-from-use", "var x = 1;\nygo.use('lib/none.js');"),
        Script("error-inside-used", "ygo.use('lib/broken.js');"),
        Script("error-uri", "decodeURIComponent('%')"),
        Script("error-in-callback", "var a = [1];\na.forEach(function (x) {\n  x.y.z;\n});"),
        // The door.
        Script("ygo-card", "var c = ygo.card('paper lantern'); [c.id, c.name, c.atk, ygo.card('900000002').name, ygo.card('nobody')].join(' ')"),
        Script("ygo-deck", "var d = ygo.deck(); [d.name, d.main.length, d.groups.Starters.length, ygo.decks().length, ygo.deck('none')].join(' ')"),
        Script("ygo-odds", "[ygo.comb(40, 5), ygo.atLeast(40, 3, 5, 1), ygo.hypergeo(40, 3, 5, 0), ygo.stats.mean([1, 2, 4]), ygo.stats.wilson(5, 10).join('/')].join(' ')"),
        Script("ygo-rng", "var r = ygo.rng(7); [r.next(), r.int(100), r.pick(['a', 'b', 'c']), r.shuffle([1, 2, 3, 4, 5]).join(''), r.draw([1, 2, 3, 4], 2).join('')].join(' ')"),
        Script("ygo-simulate", "ygo.rate(ygo.simulate(2000, 11, function (r) { return ygo.hand(ygo.deck().main, r).indexOf('Paper Lantern') >= 0; })).k"),
        Script("ygo-use", "ygo.use('lib/twice.js').twice(21) + ' ' + twice(4)"),
        Script("ygo-duel", "var t = ygo.duel.start({ seed: 3 }); var s = t.state(); [s.seats[0].hand.length, s.seats[0].deck, t.do('draw').ok].join(' ')"),
        Script("ygo-fx", "typeof ygo.fx + ' ' + Object.keys(ygo).length"),
        Script("ygo-hidden", "[typeof __ygo, typeof __print, typeof java, typeof Packages, typeof require, typeof process, typeof fetch, typeof setTimeout, typeof load].join(' ')"),
        // The last value read as data.
        Script("data-plain", "({ a: 1, b: [1.5, 'x', true, null, undefined], c: { d: -0, e: 1e20, f: 1e14 }, g: undefined, 3: 'three' })", data = true),
        Script("data-nothing", "var x = 1;", data = true),
        Script("data-function", "({ a: [{ f: function () {} }] })", data = true),
        Script("data-top-function", "(function () {})", data = true),
        Script("data-getter", "({ a: { get b() { return 1; } } })", data = true),
        Script("data-cycle", "var a = { b: [] }; a.b.push(a); a", data = true),
        Script("data-twice-is-no-cycle", "var a = { x: 1 }; [a, a]", data = true),
        Script("data-date", "({ when: new Date(0) })", data = true),
        Script("data-regexp", "[/a/]", data = true),
        Script("data-map", "[new Map()]", data = true),
        Script("data-infinite", "({ a: 1 / 0 })", data = true),
        Script("data-nan", "[0 / 0]", data = true),
        Script("data-symbol", "[Symbol('x')]", data = true),
        Script("data-error", "[new Error('x')]", data = true),
        Script("data-boxed", "[new Number(5)]", data = true),
        Script("data-boxed-text", "[new String('x')]", data = true),
        Script("data-typed-array", "[new Uint8Array(2)]", data = true),
        Script("data-arguments", "(function () { return [arguments]; })(1)", data = true),
        Script("data-made-object", "function P() { this.n = 1; } P.prototype.m = 2; new P()", data = true),
        Script("data-no-prototype", "var o = Object.create(null); o.a = 1; o", data = true),
        Script("data-hidden-key", "var o = { a: 1 }; Object.defineProperty(o, 'h', { value: function () {}, enumerable: false }); o", data = true),
        Script("data-symbol-key", "var o = { a: 1 }; o[Symbol('q')] = function () {}; o", data = true),
        Script("data-holes", "[1, , 3]", data = true),
        Script("data-deep", "var a = []; for (var i = 0; i < 60; i++) a = [a]; a", data = true),
        Script("data-many", "var a = []; for (var i = 0; i < 50001; i++) a.push(1); a", data = true),
        Script("data-many-parts", "var a = []; for (var i = 0; i < 260; i++) { a.push([]); for (var j = 0; j < 200; j++) a[i].push(j); } a", data = true),
        Script("data-big", "[9007199254740993, 1e15, 999999999999999, 0.1, 1e300, -5]", data = true),
        Script("data-stringify-replaced", "JSON.stringify = function () { return '1'; }; ({ a: 2 })", data = true),
    )

    private val root: File by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "app/settings.gradle.kts").isFile) dir = dir.parentFile
        dir ?: error("the repository's root was not found")
    }

    private fun answers(): JsonElement = buildJsonArray {
        scripts.forEach { s ->
            val api = WorldApi(host)
            val r = JsRuntime().run(s.code, "test.js", api, data = s.data)
            add(
                buildJsonObject {
                    put("name", s.name)
                    put("code", s.code)
                    if (s.data) put("data", true)
                    put("ok", r.ok)
                    put("out", r.out)
                    put("err", r.err)
                    put("value", r.value)
                    r.data?.let { put("read", it) }
                },
            )
        }
    }

    @Test
    fun theScriptsAnswerAsTheFixtureSays() {
        assertEquals(scripts.size, scripts.map { it.name }.toSet().size, "two scripts share a name")
        val file = File(root, "fixtures/world/scripts.json")
        val now = answers()
        if (System.getenv("NEUE_PARITY_WRITE") == "1") {
            file.parentFile.mkdirs()
            file.writeText((now as JsonArray).joinToString(",\n", "[\n", "\n]\n"))
        }
        assertEquals(Json.parseToJsonElement(file.readText()), now, "write it again with NEUE_PARITY_WRITE=1")
    }
}
