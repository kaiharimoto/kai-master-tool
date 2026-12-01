package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolGroup
import com.kaiharimoto.mastertool.core.ai.ToolSpec
import com.kaiharimoto.mastertool.core.ai.schema
import kotlinx.serialization.json.JsonObject

/**
 * The critic (W.4c, `W.md` §12.10): after the gates pass, a model reads the package and may **only veto** it — it can never
 * admit what the gates refused — and **fails closed**: no verdict, a verdict that does not parse, an error, no connection
 * or Codex, and the package is not admitted. It is handed the package and the gates' record, and one tool, its verdict,
 * served by a tool server of its own: it reads nothing else and writes nothing.
 */
object CodeCritic {
    const val TOOL = "critic_verdict"
    const val GATE = "a critic found nothing wrong"

    val SPEC = ToolSpec(
        TOOL,
        "Your verdict on the package shown: pass, or veto with why. One call; nothing else is yours to do.",
        schema {
            enum("verdict", "pass, or veto", listOf("pass", "veto"), required = true)
            string("why", "Why, in a sentence or two the person will read", required = true)
        },
        ToolGroup.META,
        phase = 3,
    )

    val SYSTEM = """
        You are the critic of a package of code another assistant wrote for a Yu-Gi-Oh! deck's library. The app has already
        run its tests twice, against its own maths, against mutants, and checked its output's shape; it passed. You look for
        what tests miss, and you may only veto:
        - it answers a different question than its summary says, or quietly assumes what the deck does not hold;
        - a number it reports is not what its code computes, or is copied in rather than computed;
        - its tests check its code against itself, so they would pass whatever it computed;
        - it reads the time, keeps state between runs, or depends on the order of anything unordered.
        Veto only for a fault you can point at in the code shown, and say where. If you find none, pass.
        Answer with one call of $TOOL, and nothing else.
    """.trimIndent()

    fun brief(p: CodePackage, a: Admission): String = buildString {
        append("Package ${p.name}@${p.version}, a ${p.kind}: ${p.summary}\n\n")
        append("## main\n```js\n${p.main}\n```\n\n")
        append("## tests\n```js\n${p.tests}\n```\n\n")
        append("## the app's gates\n")
        a.gates.forEach { append("- ${it.name}: ${if (it.ok) "passed" else "failed"}${if (it.words.isNotBlank()) " — " + it.words else ""}\n") }
        if (a.mutants > 0) append("- mutants caught: ${a.killed} of ${a.mutants}${if (a.survivors.isNotEmpty()) "; missed: " + a.survivors.take(8).joinToString() else ""}\n")
        if (a.flags.isNotEmpty()) append("- noticed: ${a.flags.joinToString()}\n")
        append("\nExample arguments: ${p.example}")
    }

    /** The gate from the critic's call: a pass, a veto with its why — anything else a veto (fail closed). */
    fun read(input: JsonObject?): Admission.Gate {
        val verdict = input?.let { ToolArgs.string(it, "verdict")?.trim()?.lowercase() }
        val why = input?.let { ToolArgs.string(it, "why")?.trim() }.orEmpty().take(600)
        return when (verdict) {
            "pass" -> Admission.Gate(GATE, true, why)
            "veto" -> Admission.Gate(GATE, false, "vetoed: " + why.ifBlank { "no reason given" })
            else -> closed("the critic gave no verdict")
        }
    }

    /** The critic could not judge it: refused, never let through. */
    fun closed(why: String) = Admission.Gate(GATE, false, "not judged ($why): a package goes in only past the critic")

    /** The critic's gate and the model it ran on ("" when none ran: no connection, Codex). */
    data class Verdict(val gate: Admission.Gate, val model: String = "")

    /** [a] with [v]'s gate and both models recorded — the package's author's and the critic's. */
    fun judged(a: Admission, v: Verdict, author: String): Admission = withVerdict(a, v.gate).copy(author = author, critic = v.model)

    /** [a] with the critic's gate — and only ever made stricter by it. */
    fun withVerdict(a: Admission, gate: Admission.Gate): Admission = a.copy(gates = a.gates.filter { it.name != GATE } + gate)

    /** The most of main and of its tests a critic reads: a longer package is refused, never read in part (the red team). */
    const val MAX = 12_000

    /** Why [p] is too long for the critic to read whole, or null. */
    fun tooLong(p: CodePackage): String? = when {
        p.main.length > MAX -> "main is ${p.main.length} characters; the critic reads at most $MAX whole"
        p.tests.length > MAX -> "the tests are ${p.tests.length} characters; the critic reads at most $MAX whole"
        else -> null
    }
}
