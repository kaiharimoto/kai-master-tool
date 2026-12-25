package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishCodec
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonPrimitive

/** Each gate's result, the mutants, and the words of why (W.4b; `W.md` §5.3). */
@Serializable
data class Admission(
    val gates: List<Gate>,
    val killed: Int = 0,
    val mutants: Int = 0,
    val survivors: List<String> = emptyList(),
    /** For the critic (W.4c): what code saw but does not refuse alone — a literal both in `main` and as an expected value. */
    val flags: List<String> = emptyList(),
    val at: Long = 0,
    /** The model that wrote the package, and the critic's (the review of W.4c): recorded, never assumed independent. */
    val author: String = "",
    val critic: String = "",
) {
    val passed: Boolean get() = gates.all { it.ok }

    /** The critic ran on the very model that wrote it: said wherever the package is, never treated as independent. */
    val sameModel: Boolean get() = author.isNotBlank() && author == critic

    /** " — checked by the same model that wrote it" when [sameModel], else nothing. */
    val sameModelWords: String get() = if (sameModel) " — $SAME_MODEL" else ""

    companion object {
        const val SAME_MODEL = "checked by the same model that wrote it"
    }

    @Serializable
    data class Gate(val name: String, val ok: Boolean, val words: String)
}

/**
 * Admission by code (W.4b): gates 0–5 in order, each named and kept, the first that fails ending it. The critic (W.4c)
 * comes after and may only veto. [run] runs a script in the World's sandbox and gives its last value as data — the
 * desk's `JsRuntime`; tests use the same. A mutant run past its share of [budgetMs] counts as survived.
 */
object Admit {
    /** What a run returns: its last value as data, or why it failed; [timedOut] when it ran out of time. */
    data class Ran(val data: JsonElement?, val err: String, val timedOut: Boolean = false)

    /** The app's own references a real test checks against (gate 2): its maths, instruments, simulation and engine. */
    val REFERENCES = listOf("ygo.comb", "ygo.hypergeo", "ygo.atLeast", "ygo.atMost", "ygo.handOdds", "ygo.simulate", "ygo.rate", "ygo.stats", "ygo.use", "ygo.duel", "ygo.deal")

    const val MUTANTS_DESK = 20
    const val MUTANTS_PHONE = 10
    const val BUDGET_DESK_MS = 180_000L
    const val BUDGET_PHONE_MS = 60_000L

    fun admit(p: CodePackage, run: (String) -> Ran, phone: Boolean = false, now: Long = 0, clock: () -> Long = { 0 }): Admission {
        val gates = ArrayList<Admission.Gate>()
        fun done(extra: Admission.() -> Admission = { this }) = Admission(gates.toList(), at = now).extra()
        // 0. Deterministic: the harness seeds Math.random and fixes Date (PackageHarness); said so.
        gates += Admission.Gate("deterministic", true, "Math.random seeded and Date fixed for every run")
        // 1. Its tests pass, twice, the same.
        val first = run(PackageHarness.tests(p.main, p.tests))
        val second = run(PackageHarness.tests(p.main, p.tests))
        val report = cases(first)
        val pass = when {
            first.err.isNotEmpty() -> "its tests did not run: ${first.err.take(200)}"
            report.isEmpty() -> "it has no tests (ygo.test.case)"
            report.any { !it.second } -> "a test failed: ${report.first { !it.second }.first}"
            first.data != second.data -> "its tests gave a different report the second time: it is not deterministic"
            else -> null
        }
        gates += Admission.Gate("tests pass twice", pass == null, pass ?: "${report.size} tests passed, twice, the same")
        if (pass != null) return done()
        // 2. Its tests are real: at least one checks against the app's own maths, instruments or engine.
        val refs = REFERENCES.filter { it in p.tests }
        val flags = sharedLiterals(p)
        gates += Admission.Gate(
            "tests are real", refs.isNotEmpty(),
            if (refs.isNotEmpty()) "checked against ${refs.joinToString()}" else "no test checks against the app's own maths, instruments or engine (${REFERENCES.take(5).joinToString()} …): a test that only repeats main's answer proves nothing",
        )
        if (refs.isEmpty()) return done { copy(flags = flags) }
        // 3. Its tests catch mutants.
        val most = if (phone) MUTANTS_PHONE else MUTANTS_DESK
        val budget = if (phone) BUDGET_PHONE_MS else BUDGET_DESK_MS
        val mutants = Mutants.pick(p.main, most)
        val started = clock()
        var killed = 0
        val survivors = ArrayList<String>()
        for (mu in mutants) {
            val out = if (clock() - started > budget) Ran(null, "", timedOut = true) else run(PackageHarness.tests(mu.code, p.tests))
            val caught = !out.timedOut && (out.err.isNotEmpty() || cases(out).any { !it.second })
            if (caught) killed++ else survivors += "${mu.kind}: ${mu.words}" + if (out.timedOut) " (out of time)" else ""
        }
        val enough = mutants.isEmpty() || killed * 2 >= mutants.size
        gates += Admission.Gate(
            "tests catch mutants", enough,
            if (mutants.isEmpty()) "main has nothing to mutate" else "$killed of ${mutants.size} mutants caught" + if (!enough) "; these lived: ${survivors.take(5).joinToString("; ")}" else "",
        )
        if (!enough) return done { copy(killed = killed, mutants = mutants.size, survivors = survivors, flags = flags) }
        // 4. It answers its own example (2026-12): the two gates after this read that answer, and a run that failed gave them
        // nothing to refuse, so a wrong number went past both on example arguments that were not JSON.
        val answer = if (PackageHarness.isJson(p.example)) run(PackageHarness.run(p.main, p.example)) else Ran(null, "they are not JSON")
        val broke = when {
            answer.timedOut -> "it ran out of time on its example arguments"
            answer.err.isNotEmpty() -> "it failed on its example arguments: ${answer.err.take(200)}"
            else -> null
        }
        gates += Admission.Gate(EXAMPLE, broke == null, broke ?: "main answered its example arguments")
        if (broke != null) return done { copy(killed = killed, mutants = mutants.size, survivors = survivors, flags = flags) }
        // 5. A number it answers is checked a second way: some test holds main's answer against an app reference.
        val numeric = (answer.data as? JsonObject)?.get("answer")?.let { it is JsonPrimitive && !it.isString && it.doubleOrNull != null } == true
        val secondWay = !numeric || assertions(p.tests).any { a -> "main(" in a && REFERENCES.any { it in a } }
        gates += Admission.Gate(
            SECOND_WAY, secondWay,
            if (!numeric) NO_NUMBER else if (secondWay) HELD else "it answers a number no test works out a second way with the app's maths or instruments",
        )
        if (!secondWay) return done { copy(killed = killed, mutants = mutants.size, survivors = survivors, flags = flags) }
        // 6. Typed outputs decode.
        val typed = decodes(p.kind, answer.data)
        gates += Admission.Gate("its output decodes", typed == null, typed ?: "its answer has the shape a ${p.kind} gives")
        return done { copy(killed = killed, mutants = mutants.size, survivors = survivors, flags = flags) }
    }

    /** The gate that [p]'s own example is answered. */
    const val EXAMPLE = "its example runs"
    private const val SECOND_WAY = "checked a second way"
    private const val NO_NUMBER = "its answer is not a number"
    private const val HELD = "its number is held to the app's own"

    /** Said with what a package answers when it does not vouch ([vouches]), in the person's words. */
    const val ALONE = "Not checked a second way: Ai's code worked this out, and nothing else confirmed it."

    /**
     * Whether a number of the package [a] let in may prove anything (2026-12): only where its own example answered a number a
     * test holds to the app's maths. One that answers nothing for its example and a number for other arguments, or its numbers
     * inside an object or in its lines alone, passed the gates with no number ever checked: it runs, and its answer is said
     * to be [ALONE].
     */
    fun vouches(a: Admission): Boolean = a.passed && a.gates.any { it.name == SECOND_WAY && it.words == HELD }

    /**
     * Whether [a] let a package in on nothing (2026-12): admitted before [EXAMPLE] was a gate, when an example that failed and
     * an answer that is no number read the same. Of a kind whose shape is checked, a failed run was refused as answering
     * nothing; of the others such an admission is no longer one, and the package is judged again.
     */
    fun onNothing(a: Admission, kind: String?): Boolean =
        a.gates.none { it.name == EXAMPLE } && a.gates.any { it.name == SECOND_WAY && it.ok && it.words == NO_NUMBER } && kind !in SHAPED

    /** The kinds whose answer has a shape of its own to be read as ([decodes]). */
    private val SHAPED = setOf("agent", "target", "classifier", "prior")

    /** A test's report read as (name, passed). */
    fun cases(r: Ran): List<Pair<String, Boolean>> = (r.data as? JsonArray).orEmpty().mapNotNull { e ->
        val o = e as? JsonObject ?: return@mapNotNull null
        ((o["name"] as? JsonPrimitive)?.contentOrNull ?: "") to ((o["ok"] as? JsonPrimitive)?.booleanOrNull == true)
    }

    /** Each `eq(…)`/`near(…)` assertion's own arguments: where main's answer must meet the app's own, in one assertion. */
    fun assertions(tests: String): List<String> {
        val out = ArrayList<String>()
        for (m in Regex("\\b(?:eq|near)\\(").findAll(tests)) {
            var depth = 0
            val from = m.range.last
            for (k in from until tests.length) {
                if (tests[k] == '(') depth++
                if (tests[k] == ')') { depth--; if (depth == 0) { out += tests.substring(from + 1, k); break } }
            }
        }
        return out
    }

    /** Numbers written both in main and as an expected value: for the critic, never a refusal alone. */
    private fun sharedLiterals(p: CodePackage): List<String> {
        val num = Regex("(?<![\\w.])\\d+\\.\\d+|(?<![\\w.])\\d{2,}")
        val inMain = num.findAll(p.main).map { it.value }.toSet()
        return Regex("(?:eq|near)\\([^,]*,\\s*([0-9.]+)").findAll(p.tests).map { it.groupValues[1] }.filter { it in inMain }.distinct()
            .map { "$it is in main and expected by a test: is the answer written in?" }.toList()
    }

    /** Why [data] is not the shape [kind] answers, or null. */
    fun decodes(kind: String, data: JsonElement?): String? {
        val answer = (data as? JsonObject)?.get("answer") ?: return if (kind in setOf("instrument", "evaluator")) null else "it answers nothing"
        return when (kind) {
            // W.4f: an agent's answer is its recipe, read as spawning reads it.
            "agent" -> AgentRecipe.read(answer).exceptionOrNull()?.message
            // W.4e: {name, goldfish: [conditions], mapper: {a preset}} — at least one of the two; the conditions the goldfish's own.
            "target" -> {
                val o = answer as? JsonObject
                val name = (o?.get("name") as? JsonPrimitive)?.takeIf { it.isString }?.content
                val goldfish = o?.get("goldfish")
                val mapper = o?.get("mapper")
                when {
                    o == null || name.isNullOrBlank() -> "a target answers {name, goldfish: [conditions], mapper: {preset}}"
                    goldfish == null && mapper == null -> "a target answers a goldfish end board, a Mapper preset, or both"
                    goldfish != null && runCatching { GoldfishCodec.target("check", name, "", goldfish, "ai") }.isFailure ->
                        "its goldfish conditions do not read: " + (runCatching { GoldfishCodec.target("check", name, "", goldfish, "ai") }.exceptionOrNull()?.message ?: "")
                    mapper != null && mapper !is JsonObject -> "its Mapper preset is an object of the preset's fields"
                    else -> null
                }
            }
            "classifier" -> if ((answer as? JsonObject)?.values?.all { it is JsonPrimitive && it.jsonPrimitive.isString } == true) null else "a classifier answers hands → class names"
            "prior" -> {
                val o = answer as? JsonObject
                val ps = o?.values?.map { (it as? JsonPrimitive)?.doubleOrNull }
                if (ps != null && ps.isNotEmpty() && ps.all { it != null && it in 0.0..1.0 }) null else "a prior answers each card's chance of being held, each between 0 and 1"
            }
            else -> null
        }
    }
}
