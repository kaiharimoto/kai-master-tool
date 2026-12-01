package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainItem

/**
 * A light sleep, start to end (W.3a; `W.md` §8.1, parts 0, 2, 4 and 6 — code only, no model): freeze the probes and score
 * them, find, hold every op to the gate, and score again as if every op that passed were kept. Nothing is applied: the
 * changeset waits for the person's Keep ([keep]), op by op. [read] gives a view its states and items, as `BrainItems` reads
 * them for the deck as it stands.
 */
object Sleeper {
    fun light(
        n: Int,
        deck: String,
        before: BrainView,
        itemsBefore: List<BrainItem>,
        now: Long,
        deckPrint: String = "",
        /** Part 1's runs (W.3b): the records the caller made running [SleepRecheck.plan]'s items, and what it left. */
        rechecked: List<BrainCheck> = emptyList(),
        recheckLeft: Int = 0,
        read: (BrainView) -> Pair<BrainView, List<BrainItem>>,
    ): SleepRecord {
        // Part 0: the probes, drawn and scored before anything changes.
        val probes = SleepProbes.draw(before, itemsBefore)
        val scoresBefore = SleepProbes.score(before, itemsBefore, probes)
        // Parts 2 and 4: find, then hold.
        val restates = SleepRecheck.ops(before, rechecked, 1)
        val judged = SleepGate.judge(before, restates + SleepFind.propose(before, now, restates.size + 1), probes, n, read)
        // Part 6: the after, every passing op kept.
        val passing = judged.filter { it.status == SleepOp.PROPOSED }
        val (after, itemsAfter) = read(passing.fold(before) { v, op -> SleepOps.apply(v, op, n, now).getOrThrow() })
        return SleepRecord(
            n, deck, now, SleepRecord.LIGHT, deckPrint, probes, scoresBefore, SleepProbes.score(after, itemsAfter, probes), judged,
            rechecked = rechecked.map { it.item }.distinct(), recheckLeft = recheckLeft,
        )
    }

    /**
     * The person's Keep on [op], against the brain as it is now: applied only if every entry it touches is as it was, and
     * the gate holds on the frozen probes that still pass now (an edit since may have moved one; that is not the sleep's).
     */
    fun keep(current: BrainView, itemsNow: List<BrainItem>, op: SleepOp, probes: Probes, sleep: Int, now: Long, read: (BrainView) -> Pair<BrainView, List<BrainItem>>): Result<BrainView> = runCatching {
        if (op.status != SleepOp.PROPOSED && op.status != SleepOp.UNDONE) error("only a proposed or undone change can be kept")
        val live = Probes(probes.table.filter { SleepProbes.table(current, it) }, probes.chat.filter { SleepProbes.chat(current, itemsNow, it) })
        val (after, items) = read(SleepOps.apply(current, op, sleep, now).getOrThrow())
        SleepGate.hold(current, after, live, items).firstOrNull()?.let { error(it.toString()) }
        after
    }
}
