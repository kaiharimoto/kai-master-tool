package com.kaiharimoto.mastertool.core.layout

import kotlin.math.abs

/**
 * A window placed clear of what lies on the table (kai, 2026-12-08: the opening roll's words are never under a resting
 * die). [place] keeps [want] when nothing is in the way; else it moves the window, at its own size, to the nearest place
 * inside [within] that touches none of the boxes to avoid grown by a gap. It tries up and down before sideways, since the
 * table's shared row runs across, and keeps [want] when nowhere is clear.
 */
object ClearOf {

    /** Whether two boxes share any area (touching edges do not). */
    fun overlaps(a: Slot, b: Slot): Boolean = a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom

    /**
     * Where a window wanted at [want] stands clear of [avoid], each grown by [gap]: [want] itself when it is clear, else
     * the clear place inside [within] nearest it, in steps of [step], a step sideways counting as two up or down.
     */
    fun place(want: Slot, avoid: List<Slot>, within: Slot, gap: Float = 8f, step: Float = 8f): Slot {
        val grown = avoid.map { it.inflated(gap) }
        fun clear(s: Slot) = grown.none { overlaps(it, s) }
        if (clear(want)) return want
        fun inside(s: Slot) = s.left >= within.left && s.top >= within.top && s.right <= within.right && s.bottom <= within.bottom
        val ups = (within.height / step).toInt() + 1
        val sides = (within.width / step).toInt() + 1
        var best: Slot? = null
        var bestCost = Float.MAX_VALUE
        for (j in -ups..ups) for (i in -sides..sides) {
            val cost = abs(j * step) + 2f * abs(i * step)
            if (cost >= bestCost) continue
            val s = Slot(want.left + i * step, want.top + j * step, want.width, want.height)
            if (inside(s) && clear(s)) {
                best = s
                bestCost = cost
            }
        }
        return best ?: want
    }
}
