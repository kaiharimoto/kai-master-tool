package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.playbook.Play

/**
 * A sleep's ops applied to a view and undone (W.3a; `W.md` §8.5). An op applies only when every entry it touches is as it
 * was when the op was proposed ([SleepRev]): an edit made meanwhile wins, and the op is dropped and said (§8.4, 6).
 */
object SleepOps {
    /** [view] with [op] applied; or why not, in words. States are the caller's to read again. */
    fun apply(view: BrainView, op: SleepOp, sleep: Int, now: Long = 0): Result<BrainView> = runCatching {
        val book = view.book
        for ((id, rev) in op.revs) {
            val p = book.entry(raw(id)) ?: error("${id} is gone since the sleep proposed this")
            if (SleepRev.of(p) != rev) error("${id} was edited since the sleep proposed this, and the edit wins")
        }
        when (op.kind) {
            SleepOp.COOL -> view.copy(marks = view.marks.copy(cold = view.marks.cold + op.ids))
            // A run's records put in: each the latest of its item and kind, so the state reads from it.
            SleepOp.RESTATE -> view.copy(checks = op.records.fold(view.checks) { all, r -> BrainChecks.put(all, r) })
            SleepOp.MERGE -> {
                val into = raw(op.into)
                val successor = book.entry(into) ?: error("its successor ${op.into} is gone")
                val gone = op.ids.map(::raw).filter { it != into }
                val olds = gone.map { book.entry(it) ?: error("p:$it is gone") }
                // Every source of every original carried to the successor, in order and once: nothing a source said is lost.
                val sources = (successor.sources + olds.flatMap { it.sources }).distinctBy { it.ref.trim().lowercase() }
                val merged = successor.copy(sources = sources, updatedAt = maxOf(successor.updatedAt, olds.maxOfOrNull { it.updatedAt } ?: 0))
                view.copy(
                    book = book.copy(
                        entries = book.entries.filter { it.id !in gone }.map { if (it.id == into) merged else it },
                        forwards = book.forwards + gone.associateWith { into },
                    ),
                    archive = view.archive + olds.map { Archived(it, sleep, into, now) },
                )
            }
            else -> error("Sleep has no op called ${op.kind}")
        }
    }

    /** [view] with [op] taken back: a cooled item warm again; a merge's originals back by id, whole, and their forwards gone. */
    fun undo(view: BrainView, op: SleepOp): Result<BrainView> = runCatching {
        when (op.kind) {
            SleepOp.COOL -> view.copy(marks = view.marks.copy(cold = view.marks.cold - op.ids.toSet()))
            SleepOp.RESTATE -> view.copy(checks = view.checks.filterNot { it in op.records } + op.recordsBefore.filterNot { it in view.checks })
            SleepOp.MERGE -> {
                val into = raw(op.into)
                val ids = op.ids.map(::raw)
                val gone = ids.filter { it != into }
                if (gone.any { view.book.entry(it) != null }) error("an original is already back")
                // The successor as it was before the merge, unless it was edited since: then the edit stays, and only the originals return.
                val beforeInto = op.before.firstOrNull { it.id == into }
                val now = view.book.entry(into)
                val keepEdit = now != null && beforeInto != null && now.updatedAt > maxOf(beforeInto.updatedAt, op.before.maxOf { it.updatedAt })
                val restored = op.before.filter { it.id in gone }
                val entries = view.book.entries.map { if (it.id == into && beforeInto != null && !keepEdit) beforeInto else it } + restored
                // The book's own order: the originals where they stood, by id's number when it has one.
                view.copy(
                    book = view.book.copy(entries = entries.sortedBy { order(it, op.before) }, forwards = view.book.forwards - gone.toSet()),
                    archive = view.archive.filterNot { a -> a.play.id in gone && a.into == into },
                )
            }
            else -> error("Sleep has no op called ${op.kind}")
        }
    }

    /** `p:line-3` → `line-3`. */
    fun raw(id: String): String = id.removePrefix("p:")

    private fun order(p: Play, before: List<Play>): Int = p.id.substringAfterLast('-').toIntOrNull() ?: (100_000 + before.indexOfFirst { it.id == p.id })
}
