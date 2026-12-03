package com.kaiharimoto.mastertool.core.ai.swarm.measure

import com.kaiharimoto.mastertool.core.ai.BlindWork

/**
 * The weekly sealed exam (Phase X, `X.md` §14.2): one sitting a week per deck with a course, on the keeper's-grade route,
 * never Codex, with the deck's writers drained first. Its score goes to the regional view as one whole-deck reading and to
 * the progress chapter. **Nothing reads the score to choose work or to rate a part** (`SwarmLawTest`): two falls in a row
 * raise a hold for the person, and that is its only effect.
 */
object SealedExam {
    /**
     * **Switched off this release** (the X.5 review): built, but a course with nothing to ask held writing back for good,
     * a Codex panel held the campaign to one writer, and its read-back could sit twice. Off, a campaign never sits it,
     * never holds writers for it and logs nothing of it; fixed and switched on in the next patch.
     */
    const val ENABLED = false

    const val WEEK_MS = 7L * 24 * 3_600_000L

    /** Whether a sitting is due: none yet, or the last a week ago — never while [ENABLED] is off. */
    fun due(lastAt: Long?, now: Long, enabled: Boolean = ENABLED): Boolean = enabled && (lastAt == null || now - lastAt >= WEEK_MS)

    /** Why the sitting may not start now: Codex (blind work), or writers still at work on the deck. */
    fun refusal(provider: String?, writersRunning: Int): String? =
        BlindWork.refusal(provider, "The sealed exam") ?: if (writersRunning > 0) "the deck's writers are still at work: they finish first" else null

    /** One sitting: each question right or not, in its order. */
    data class Sitting(val at: Long, val right: List<Boolean>) {
        val score: Double get() = if (right.isEmpty()) 0.0 else right.count { it }.toDouble() / right.size
    }

    /**
     * McNemar's exact two-sided p for [now] against [before] on the questions both sat (in order): the discordant pairs, by
     * the binomial at one half.
     */
    fun mcnemar(before: Sitting, now: Sitting): Double {
        val n = minOf(before.right.size, now.right.size)
        var b = 0
        var c = 0
        for (i in 0 until n) {
            if (before.right[i] && !now.right[i]) b++
            if (!before.right[i] && now.right[i]) c++
        }
        val d = b + c
        if (d == 0) return 1.0
        val k = minOf(b, c)
        var tail = 0.0
        var coef = 1.0
        // P(X <= k) for X ~ Bin(d, 1/2), built term by term.
        for (i in 0..k) {
            if (i > 0) coef = coef * (d - i + 1) / i
            tail += coef
        }
        val p = 2 * tail / Math2.pow2(d)
        return p.coerceAtMost(1.0)
    }

    /** Two sittings in a row that fell: what raises a hold for the person (its only effect). */
    fun twoFalls(sittings: List<Sitting>): Boolean {
        val s = sittings.sortedBy { it.at }.takeLast(3)
        return s.size == 3 && s[1].score < s[0].score && s[2].score < s[1].score
    }

    private object Math2 {
        fun pow2(n: Int): Double {
            var r = 1.0
            repeat(n) { r *= 2 }
            return r
        }
    }
}
