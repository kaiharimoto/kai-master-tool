package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.playbook.Play

/**
 * Sleep's part 1, Re-check (W.3b; `W.md` §8.1): every stale item run again on the deck and the effects as they are,
 * cheapest first — cards, then matchups, then lines within a budget of runs — and each item's new records proposed as a
 * restate op. A state moves only by a run's record: never typed, never a record taken away ([SleepGate]'s rule of runs).
 * A line through a card whose effect is not written now reads uncheckable, never contradicted (`LineReach`).
 */
object SleepRecheck {
    /** Lines run again in one sleep; the rest wait for the next (said in the record). */
    const val LINES = 8

    private val ORDER = listOf(Play.Kind.CARD, Play.Kind.MATCHUP, Play.Kind.LINE)

    /** The stale entries to run again, cheapest first, and how many lines the budget leaves for the next sleep. */
    fun plan(view: BrainView): Pair<List<Play>, Int> {
        val stale = view.book.entries
            .filter { view.states["p:${it.id}"] == BrainState.STALE && it.kind in ORDER && "p:${it.id}" !in view.marks.pinned }
            .sortedBy { ORDER.indexOf(it.kind) }
        val lines = stale.filter { it.kind == Play.Kind.LINE }
        val kept = stale.filter { it.kind != Play.Kind.LINE } + lines.take(LINES)
        return kept to (lines.size - minOf(lines.size, LINES))
    }

    /** One restate op an item, from [records] a run just made: each with the records it takes the place of. */
    fun ops(view: BrainView, records: List<BrainCheck>, from: Int): List<SleepOp> =
        records.groupBy { it.item }.entries.mapIndexedNotNull { i, (item, made) ->
            val p = view.book.entry(SleepOps.raw(item)) ?: return@mapIndexedNotNull null
            val replaced = view.checks.filter { c -> c.item == item && made.any { it.kind == c.kind } }
            // A run that found what the brain already holds changes nothing: no op.
            if (made.all { m -> replaced.any { it.kind == m.kind && it.state == m.state && it.why == m.why } }) return@mapIndexedNotNull null
            SleepOp(
                from + i, SleepOp.RESTATE, listOf(item),
                why = made.joinToString("; ") { "${it.kind} ${it.state}: ${it.why}" },
                revs = mapOf(item to SleepRev.of(p)), before = listOf(p),
                records = made, recordsBefore = replaced,
            )
        }.mapIndexed { i, op -> op.copy(n = from + i) }
}
