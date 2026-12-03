package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecheck

/**
 * The code-only re-check at each cycle's start (Phase X, `X.md` §12, D6): the stale items run again by the app's own checks.
 * **It is not a sleep** — it changes no item's words, makes no changeset and moves states only as a check moves them. So its
 * plan is the ids to check and nothing else; the checks themselves are `brain_check`'s runs, writing their records as ever.
 */
object SwarmRecheck {
    /** The ids (`p:<id>`) to run again this cycle, cheapest first, and how many lines wait for the next. */
    fun plan(view: BrainView): Pair<List<String>, Int> {
        val (items, later) = SleepRecheck.plan(view)
        return items.map { "p:${it.id}" } to later
    }
}
