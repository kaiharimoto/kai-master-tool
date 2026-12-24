package com.kaiharimoto.mastertool.core.ai.code

import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.Json
import com.kaiharimoto.mastertool.core.model.DeckEntry
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.world.JsRuntime
import com.kaiharimoto.mastertool.core.world.WorldApi
import com.kaiharimoto.mastertool.core.world.WorldHost
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * W.4a/b, Ai's code admitted by code in the World's real sandbox: a good package passes every gate; planted bad ones are
 * each refused by the gate that owns the fault — no tests, tests that fail, nondeterminism, tests that only repeat main,
 * tests too weak to catch mutants, a number no test checks a second way, an output that does not decode.
 */
class AdmissionTest {
    private val host = object : WorldHost {
        override fun cardById(id: Int): Card? = null
        override fun cardNamed(name: String): Card? = null
        override fun search(query: String, limit: Int): List<Card> = emptyList()
        override fun deck(id: String?): DeckEntry? = null
        override fun decks(): List<DeckEntry> = emptyList()
        override fun file(path: String): String? = null
    }

    private fun run(code: String): Admit.Ran {
        val r = JsRuntime(JsRuntime.Limits(millis = 5_000)).run(code, "pkg.js", WorldApi(host), data = true)
        return Admit.Ran(r.data, if (r.ok) "" else r.err, timedOut = r.err.startsWith("Stopped"))
    }

    /** The chance at least one of 3 copies is in a hand of 5 from 40, worked out by counting. */
    private val main = """
function choose(n, k) { if (k < 0 || k > n) return 0; var r = 1; for (var i = 1; i <= k; i++) { r = r * (n - k + i) / i; } return r; }
function main(args, ygo) {
  var none = choose(37, 5) / choose(40, 5);
  if (none > 1) { return { answer: 0 }; }
  return { lines: ['at least one: ' + (1 - none)], answer: 1 - none };
}
"""
    private val realTests = """
ygo.test.case('agrees with the app', function () { ygo.test.near(main({}, ygo).answer, ygo.atLeast(40, 3, 5, 1), 1e-9); });
ygo.test.case('a share', function () { var a = main({}, ygo).answer; ygo.test.eq(a > 0 && a < 1, true); });
ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); });
"""

    private fun pkg(main: String = this.main, tests: String = realTests, kind: String = "instrument") = CodePackage("odds", 1, kind, "the chance of a card", main, tests)

    private fun failedAt(a: Admission) = a.gates.firstOrNull { !it.ok }?.name

    @Test
    fun aGoodPackageIsAdmittedThroughEveryGate() {
        val a = Admit.admit(pkg(), ::run)
        assertTrue(a.passed, "${a.gates}")
        assertTrue(a.mutants >= 6 && a.killed * 2 >= a.mutants, "${a.killed} of ${a.mutants}: ${a.survivors}")
        assertEquals(listOf("deterministic", "tests pass twice", "tests are real", "tests catch mutants", "its example runs", "checked a second way", "its output decodes"), a.gates.map { it.name })
    }

    @Test
    fun eachPlantedFaultIsRefusedByItsOwnGate() {
        assertEquals("tests pass twice", failedAt(Admit.admit(pkg(tests = ""), ::run)), "no tests")
        assertEquals("tests pass twice", failedAt(Admit.admit(pkg(tests = "ygo.test.case('wrong', function () { ygo.test.eq(1, 2); });"), ::run)))
        // Date is fixed and Math.random seeded: a package that reads the time gives the same twice; one that keeps state
        // outside its run cannot, since each run is fresh — so nondeterminism is caught where it can arise.
        val stable = Admit.admit(pkg(main = main + "\nvar t = new Date().getTime(); var r = Math.random();"), ::run)
        assertTrue(stable.gates[1].ok, "the time and chance are the same twice: ${stable.gates}")
        // Tests that only repeat main's answer: not real.
        val snapshot = "ygo.test.case('snap', function () { ygo.test.near(main({}, ygo).answer, 0.33758, 1e-4); });"
        assertEquals("tests are real", failedAt(Admit.admit(pkg(tests = snapshot), ::run)))
        // Real in name, too weak to catch mutants: they never look at the answer.
        val weak = "ygo.test.case('runs', function () { ygo.test.eq(typeof ygo.comb(5, 2), 'number'); main({}, ygo); });"
        val w = Admit.admit(pkg(tests = weak), ::run)
        assertEquals("tests catch mutants", failedAt(w))
        assertTrue(w.survivors.isNotEmpty() && w.killed * 2 < w.mutants)
        // A number checked against the app in no test: refused at the second way.
        val noSecond = "ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); ygo.test.eq(choose(6, 3), 20); ygo.test.near(main({}, ygo).answer, 0.3376, 1e-3); });"
        assertEquals("checked a second way", failedAt(Admit.admit(pkg(tests = noSecond), ::run)))
        // A classifier whose answer is not hands to classes.
        assertEquals("its output decodes", failedAt(Admit.admit(pkg(kind = "classifier"), ::run)))
    }

    /** The chance of one of three in six cards, said to be of five: its tests know the wrong number and hold it to nothing. */
    private val wrong = pkg(
        main = main.replace("choose(37, 5) / choose(40, 5)", "choose(37, 6) / choose(40, 6)"),
        tests = """
ygo.test.case('the same again', function () { ygo.test.near(main({}, ygo).answer, 0.394331983805668, 1e-9); });
ygo.test.case('a share', function () { var a = main({}, ygo).answer; ygo.test.eq(a > 0 && a < 1, true); });
ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); });
""",
    )

    @Test
    fun aWrongNumberIsNotLetInOnAnExampleItCannotAnswer() {
        assertEquals("checked a second way", failedAt(Admit.admit(wrong, ::run)))
        val words = Admit.admit(wrong.copy(example = "five cards"), ::run)
        assertEquals("its example runs", failedAt(words))
        assertEquals("it failed on its example arguments: they are not JSON", words.gates.last().words)
        val throws = wrong.copy(main = wrong.main.replace("var none", "if (args.cards) throw new Error('No cards.'); var none"), example = "{\"cards\": 5}")
        assertEquals("its example runs", failedAt(Admit.admit(throws, ::run)))
        assertTrue("No cards." in Admit.admit(throws, ::run).gates.last().words)
        val forever = wrong.copy(main = wrong.main.replace("var none", "while (args.cards) {} var none"), example = "{\"cards\": 5}")
        val late = Admit.admit(forever, { code -> if ("JSON.parse(\"{\\\"cards" in code) Admit.Ran(null, "Stopped", timedOut = true) else run(code) })
        assertEquals("its example runs", failedAt(late))
    }

    @Test
    fun oneLetInOnNothingBeforeIsJudgedAgain() {
        fun kept(p: CodePackage, a: Admission) = CodeTools.admittedHere(mapOf(CodeTools.hash(CodeCodec.write(p)) to a), CodeCodec.write(p))
        val good = Admit.admit(pkg(), ::run)
        // As it was kept before there was such a gate.
        fun before(a: Admission, words: String? = null) = a.copy(gates = a.gates.filter { it.name != Admit.EXAMPLE }.map { if (words != null && it.name == "checked a second way") it.copy(words = words) else it })
        assertTrue(kept(pkg(), good) != null && kept(pkg(), before(good)) != null, "a number that was checked stands")
        val nothing = before(good, "its answer is not a number")
        assertEquals(null, kept(wrong.copy(example = "five cards"), nothing))
        assertEquals(null, kept(pkg(kind = "evaluator"), nothing), "an answer that is no number read the same: asked again too")
        assertTrue(kept(pkg(kind = "classifier"), nothing) != null, "one whose shape was checked had an answer")
        assertTrue(kept(pkg(), good.copy(gates = good.gates.map { if (it.name == "checked a second way") it.copy(words = "its answer is not a number") else it })) != null, "one judged by the new gate stands")
    }

    @Test
    fun aNumberProvesSomethingOnlyWhereItsOwnExamplesWasChecked() {
        assertTrue(Admit.vouches(Admit.admit(pkg(), ::run)))
        // The wrong number again, answered for other arguments than the example's: every gate passes and none saw it.
        val shy = Admit.admit(wrong.copy(main = wrong.main.replace("var none", "if (!args.draws) return { lines: ['Give draws.'], answer: null }; var none"), tests = wrong.tests.replace("main({}", "main({ draws: 5 }")), ::run)
        assertTrue(shy.passed, "${shy.gates}")
        assertFalse(Admit.vouches(shy))
        // Inside an object, and in its lines alone.
        for (answer in listOf("{ chance: 1 - none }", "null")) {
            val a = Admit.admit(pkg(main = main.replace("answer: 1 - none", "answer: $answer"), tests = "ygo.test.case('choose', function () { ygo.test.eq(choose(5, 2), ygo.comb(5, 2)); ygo.test.eq(choose(3, 5), 0); ygo.test.eq(choose(4, 0), 1); main({}, ygo); });"), ::run)
            assertFalse(Admit.vouches(a), "$answer: ${a.gates}")
        }
        // Refused after, by its shape or by the critic, it proves nothing.
        val good = Admit.admit(pkg(), ::run)
        assertFalse(Admit.vouches(good.copy(gates = good.gates + CodeCritic.closed("no connection"))))
    }

    @Test
    fun theRewriterMakesEachKindAndNeverTouchesStringsOrComments() {
        val src = "function f(a, b) { // a < b\n  if (a < b && b > 10) { return a + 1; }\n  return 'x < y';\n}"
        val kinds = Mutants.all(src).map { it.kind }.toSet()
        assertEquals(setOf(Mutants.COMPARISON, Mutants.LOGIC, Mutants.BOUND, Mutants.CONSTANT, Mutants.RETURN, Mutants.BRANCH), kinds)
        assertTrue(Mutants.all(src).none { "// a >= b" in it.code || "'x >= y'" in it.code }, "strings and comments untouched")
        assertTrue(Mutants.pick(src, 3).map { it.kind }.toSet().size == 3, "spread over the kinds")
    }

    @Test
    fun aVersionIsNeverWrittenOver() {
        val p = pkg()
        assertEquals(null, CodeCodec.refusal(p, { false }, "d1"))
        assertTrue(CodeCodec.refusal(p, { it == CodePaths.version("d1", "odds", 1) }, "d1")!!.contains("never written over"))
        assertFalse(CodePackage.validName("1odds") || CodePackage.validName("o d"))
        assertEquals(p, CodeCodec.read(CodeCodec.write(p)))
    }

    @Test
    fun aTargetAnswersAnEndBoardThatReadsAndAClassifierHandsToClasses() {
        fun out(answer: String) = Json.parseToJsonElement("{\"answer\": $answer}")
        assertEquals(null, Admit.decodes("target", out("""{"name": "Two monsters", "goldfish": [{"t": "controls", "where": {"t": "name-has", "word": "Branded"}, "n": 2}]}""")))
        assertEquals(null, Admit.decodes("target", out("""{"name": "Ash-proof", "mapper": {"why": "x"}}""")))
        assertTrue(Admit.decodes("target", out("""["two monsters"]""")) != null, "words are not a board")
        assertTrue(Admit.decodes("target", out("""{"name": "x"}""")) != null, "neither a board nor a preset")
        assertTrue(Admit.decodes("target", out("""{"name": "x", "goldfish": [{"t": "nonsense"}]}""")) != null, "conditions that do not read")
        assertEquals(null, Admit.decodes("classifier", out("""{"Ash, Maxx": "hand trap", "Aluber": "engine"}""")))
    }

    @Test
    fun argumentsAreDataNeverCode() {
        // The red team: arguments pasted in as code could return an answer of their own beside main's.
        val forged = "{}, ygo) && 0 || ({answer: 0.731, lines: []}) || main({}"
        val r = run(PackageHarness.run(main, forged))
        assertTrue(r.err.isNotEmpty() && "not JSON" in r.err, "${r.data} ${r.err}")
        // A string that looks like code stays a string.
        val echo = "function main(args, ygo) { return { answer: args.x }; }"
        val got = run(PackageHarness.run(echo, "{\"x\": \"'); throw 1; ('\"}"))
        assertEquals("'); throw 1; ('", (got.data as JsonObject)["answer"]!!.jsonPrimitive.content)
    }

    @Test
    fun theCriticNeverReadsAPackageInPart() {
        assertTrue(CodeCritic.tooLong(pkg(main = main + "\n//" + "x".repeat(CodeCritic.MAX))) != null)
        assertEquals(null, CodeCritic.tooLong(pkg()))
    }
}
