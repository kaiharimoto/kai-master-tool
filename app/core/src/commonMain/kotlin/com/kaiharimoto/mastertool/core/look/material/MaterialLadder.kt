package com.kaiharimoto.mastertool.core.look.material

/**
 * The CPU path's ladder (`docs/neue-ui/MATERIAL.md` §4.4), held to 10 % of one core awake, chosen from the last 30 steps'
 * cost at kai's pixel and changed at most every 10 s, so it never flickers: 1, 15 steps a second; 2, 7.5; 3, 5; 4, 5 with
 * the tile at twice kai's pixel while it moves (a quarter of the work). The motion stays continuous on every rung: the
 * offsets integrate time, so fewer steps are a coarser cadence, not a slower ground.
 */
class MaterialLadder(private var changed: Long, private val holdNs: Long = HOLD_NS) {
    private val costs = LongArray(WINDOW)
    private var n = 0

    /** The rung, 1 to 4. */
    var rung = 1
        private set

    /** Which steps are taken: every one, every second or every third. */
    val every: Int get() = if (rung == 1) 1 else if (rung == 2) 2 else 3

    /** Rung four: the tile at twice kai's pixel while it moves. */
    val coarse: Boolean get() = rung == 4

    /** A step's cost, as kai's pixel would have it. */
    fun record(costNs: Long, wallNs: Long) {
        costs[n % WINDOW] = costNs
        n += 1
        if (n < WINDOW || wallNs - changed < holdNs) return
        val median = costs.sortedArray()[WINDOW / 2]
        val rate = if (median <= 0) Double.MAX_VALUE else BUDGET / (median / 1e9)
        val next = if (rate >= 15) 1 else if (rate >= 7.5) 2 else if (rate >= 5) 3 else 4
        if (next != rung) {
            rung = next
            changed = wallNs
        }
    }

    companion object {
        const val WINDOW = 30
        const val HOLD_NS = 10_000_000_000L
        const val BUDGET = 0.10
    }
}
