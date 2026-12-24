package com.kaiharimoto.mastertool.core.ai.evidence

import kotlin.math.abs
import kotlin.math.pow

/**
 * The numbers a claim stakes itself on, and whether a check produced them (1.0.98, kai: "how can we have a reliable way
 * to check the work of an AI?"). Code, not a model, decides: a percentage, a probability, odds "1 in 4" or "3 out of 10"
 * in what Ai writes must appear in what a tool computed — at the precision Ai wrote it — or it is a number nobody
 * checked. Counts, Levels, ATK and turn numbers are not claims of this kind and are left alone.
 */
object Numbers {
    /** One number a claim makes, as a fraction of one (74.2 % and 0.742 are both 0.742), and how precisely it was written. */
    data class Claimed(val written: String, val value: Double, val decimals: Int)

    /** What may stand between a number and its sign: spaces of any kind, what cannot be seen, and marks of emphasis. */
    private const val GAP = """[\s\u00a0\u2000-\u200f\u2028-\u202f\u205f-\u2064\u3000\ufeff*_~`]{0,6}"""

    /** The sign itself, or the word for it. */
    private const val SIGN = """(?:[%\uff05\ufe6a\u066a]|per[\s\u00a0-]?cent(?![A-Za-z])|pct(?![A-Za-z]))"""

    /** Nothing that would make the number before it another one. A full stop that ends a sentence is no part of it. */
    private const val ENDS = """(?![A-Za-z0-9]|\.\d)"""
    private const val NUMBER = """(?<![A-Za-z0-9.])(\d{1,3}(?:\.\d+)?)"""

    private val percent = Regex("$NUMBER$GAP$SIGN", RegexOption.IGNORE_CASE)
    private val odds = Regex(
        """(?<![\w.])(\d+(?:\.\d+)?)[*_]{0,3}[\s\u00a0-]+(?:in|out\s+of)[\s\u00a0-]+[*_]{0,3}(\d+(?:\.\d+)?)$ENDS""", RegexOption.IGNORE_CASE,
    )
    private val decimal = Regex("""(?<![\w.%])(0\.\d+)(?![A-Za-z0-9]|\.\d|$GAP$SIGN)""", RegexOption.IGNORE_CASE)
    private val any = Regex("""-?\d+(?:\.\d+)?(?:[eE]-?\d+)?""")
    private val range = Regex("$NUMBER$GAP(?:[\\u2013\\u2014-]|to)$GAP(\\d{1,3}(?:\\.\\d+)?)$GAP$SIGN", RegexOption.IGNORE_CASE)
    private val slash = Regex("""(?<![\w.])(\d+)\s*/\s*(\d+)$ENDS""")
    /** "9/10 hands": a share of what is counted, never "3/3 copies" or a date. */
    private val share = Regex(
        """(?<![\w./])(\d+)\s*/\s*(\d+)[*_]{0,3}\s+(?:(?:opening|sample|test|dealt)\s+)?(?:hands?|games?|matches|times|openings|duels|deals|tries)(?![A-Za-z])""",
        RegexOption.IGNORE_CASE,
    )
    private val keyed = Regex(""""([A-Za-z_]+)"\s*:\s*(-?\d+(?:\.\d+)?(?:[eE]-?\d+)?)""")
    private val probabilityKey = Regex("""^(p|prob|probability|odds|rate|share|chance|pct|percent|reached|reach|winrate|win_rate|expected)$|probab|percent|chance|_rate$|_pct$|_share$""", RegexOption.IGNORE_CASE)

    /** The tools whose whole answer is a computed number, read [bare] by [values]: a calculation and a script's run. */
    val BARE_TOOLS: Set<String> = setOf("calculate", "world_run")

    /** The percentages, odds and probabilities in [text], in the order written. */
    fun claimed(text: String): List<Claimed> {
        val out = mutableListOf<Pair<Int, Claimed>>()
        percent.findAll(text).forEach { m ->
            val n = m.groupValues[1]
            out += m.range.first to Claimed(m.value, n.toDouble() / 100, decimalsOf(n) + 2)
        }
        // "70–75 %" claims both its ends: the second is read as any percentage is.
        val ranges = range.findAll(text).toList()
        ranges.forEach { m -> m.groupValues[1].let { n -> out += m.range.first to Claimed(m.value, n.toDouble() / 100, decimalsOf(n) + 2) } }
        for (counted in listOf(odds, share)) counted.findAll(text).forEach { m ->
            val a = m.groupValues[1].toDouble()
            val b = m.groupValues[2].toDouble()
            // "1 in 4" is odds; "4 in 40" too. A denominator under the numerator is not ("5 in 3 copies" never is).
            if (b > 0 && a <= b) out += m.range.first to Claimed(m.value, a / b, 3)
        }
        decimal.findAll(text).filter { m -> ranges.none { m.range.first in it.range } }
            .forEach { m -> out += m.range.first to Claimed(m.value, m.value.toDouble(), decimalsOf(m.value)) }
        return out.sortedBy { it.first }.map { it.second }
    }

    /**
     * The probabilities [source] states. Strict unless [bare] (2026-10, the red team's finding 4): a number counts only
     * where it is written as one — a percentage (each end of "0.9–11.4 %" too), a decimal 0.x, odds "1 in 4", "3 out of
     * 10" or "3/10", or a JSON value under a key that names a probability. Read loosely, every number in a deck's listing
     * proved something: "main 40" proved "bricks 40 %". [bare] reads every number too, as itself and as a percentage, for
     * the tools whose whole answer is a number they computed ([BARE_TOOLS]).
     */
    fun values(source: String, bare: Boolean = false): List<Double> = buildList {
        percent.findAll(source).forEach { m -> add(m.groupValues[1].toDouble() / 100) }
        range.findAll(source).forEach { m ->
            add(m.groupValues[1].toDouble() / 100)
            add(m.groupValues[2].toDouble() / 100)
        }
        decimal.findAll(source).forEach { m -> add(m.value.toDouble()) }
        odds.findAll(source).forEach { m ->
            val a = m.groupValues[1].toDouble()
            val b = m.groupValues[2].toDouble()
            if (b > 0 && a <= b) add(a / b)
        }
        slash.findAll(source).forEach { m ->
            val a = m.groupValues[1].toDouble()
            val b = m.groupValues[2].toDouble()
            if (b > 0 && a <= b) add(a / b)
        }
        keyed.findAll(source).forEach { m ->
            if (!probabilityKey.containsMatchIn(m.groupValues[1])) return@forEach
            val v = m.groupValues[2].toDoubleOrNull() ?: return@forEach
            if (v in 0.0..1.0) add(v) else if (v in 0.0..100.0) add(v / 100)
        }
        if (bare) {
            any.findAll(source).forEach { m ->
                val v = m.value.toDoubleOrNull() ?: return@forEach
                add(v)
                if (v in 0.0..100.0) add(v / 100)
            }
        }
    }

    /**
     * Whether [claim] is one of [sources]' numbers at the precision it was written: "74%" is 0.742, "74.2%" is 0.7418,
     * never 0.75; a source's number rounded the way the claim was matches, a different number never does.
     */
    fun found(claim: Claimed, sources: List<Double>): Boolean {
        val half = 0.5 * 10.0.pow(-claim.decimals) + 1e-9
        return sources.any { abs(it - claim.value) <= half }
    }

    /** The claims in [text] no source computed: what a check found missing. [bare] are read [values]' loose way. */
    fun unsourced(text: String, sources: List<String>, bare: List<String> = emptyList()): List<Claimed> {
        val claims = claimed(text)
        if (claims.isEmpty()) return emptyList()
        val vs = sources.flatMap { values(it) } + bare.flatMap { values(it, bare = true) }
        return claims.filter { !found(it, vs) }
    }

    /** Whether [text] marks itself an estimate — Ai's judgment, not a computed number — in so many words. */
    fun isEstimate(text: String): Boolean {
        val low = text.lowercase()
        return "(estimate)" in low || "estimate:" in low || "my estimate" in low || "roughly estimated" in low
    }

    private fun decimalsOf(n: String): Int = n.substringAfter('.', "").length
}
