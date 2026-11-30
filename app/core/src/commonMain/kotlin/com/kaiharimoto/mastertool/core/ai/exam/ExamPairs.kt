package com.kaiharimoto.mastertool.core.ai.exam

import com.kaiharimoto.mastertool.core.duel.mapper.compare.PairedMath
import kotlin.math.round

/**
 * Two sittings of the exam on the positions both asked, position by position (wave 1, 2026-11, the red team on the exam:
 * forty positions with 80 % ranges of about ten points each way, and `compare` read two raw percentages as a change). Each
 * shared position is a pair of answers — the first play right or not, a missed answer wrong — and only the positions whose
 * answer changed say anything: the exact McNemar test on them ([PairedMath.mcnemar], the one the Mapper and Shootout use)
 * tells a change from chance. Below [ALPHA] it is called a change; above it, "within noise".
 */
data class ExamPairs(
    /** Positions both sittings asked. */
    val shared: Int,
    /** Right in both. */
    val both: Int,
    /** Right only in A, the earlier sitting or the control. */
    val onlyA: Int,
    /** Right only in B, the later sitting or the learned one. */
    val onlyB: Int,
    /** Right in neither. */
    val neither: Int,
) {
    /** A's and B's first-play agreement on the shared positions. */
    val a: Double get() = if (shared == 0) 0.0 else (both + onlyA).toDouble() / shared
    val b: Double get() = if (shared == 0) 0.0 else (both + onlyB).toDouble() / shared

    /** The positions whose answer changed: all the test reads. */
    val discordant: Int get() = onlyA + onlyB

    /** The exact two-sided McNemar p of the split of [discordant]: 1 when none changed. */
    val p: Double get() = PairedMath.mcnemar(onlyA, onlyB)

    /** No more than chance would often give. */
    val withinNoise: Boolean get() = p > ALPHA

    /** The call, in words: "within noise (p 0.38: 3 positions better, 2 worse)". */
    fun call(): String {
        val split = "$onlyB position${if (onlyB == 1) "" else "s"} better, $onlyA worse"
        return when {
            discordant == 0 -> "no position changed"
            withinNoise -> "within noise (p ${p2(p)}: $split)"
            onlyB > onlyA -> "better beyond noise (p ${p2(p)}: $split)"
            else -> "worse beyond noise (p ${p2(p)}: $split)"
        }
    }

    companion object {
        /** A change is called below this p; above it the two are within noise. */
        const val ALPHA = 0.05

        /** [a] against [b] on the positions both asked, each once (a sitting's first answer to a position counts). */
        fun of(a: ExamRun, b: ExamRun): ExamPairs {
            val first = a.answers.distinctBy { it.id }.associate { it.id to (it.first && !it.missed) }
            val second = b.answers.distinctBy { it.id }.associate { it.id to (it.first && !it.missed) }
            val ids = first.keys intersect second.keys
            var both = 0
            var onlyA = 0
            var onlyB = 0
            var neither = 0
            for (id in ids) {
                val x = first.getValue(id)
                val y = second.getValue(id)
                when {
                    x && y -> both++
                    x -> onlyA++
                    y -> onlyB++
                    else -> neither++
                }
            }
            return ExamPairs(ids.size, both, onlyA, onlyB, neither)
        }

        private fun p2(x: Double): String {
            if (x < 0.001) return "< 0.001"
            val r = round(x * 1000) / 1000.0
            return r.toString()
        }
    }
}
