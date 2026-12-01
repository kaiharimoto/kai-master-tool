package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Source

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
                val sources = (successor.sources + olds.flatMap { it.sources } + op.content?.sources.orEmpty()).distinctBy { it.ref.trim().lowercase() }
                val stamp = maxOf(successor.updatedAt, olds.maxOfOrNull { it.updatedAt } ?: 0, op.content?.updatedAt ?: 0)
                // Ai's merge (W.3c) writes new words: the successor keeps its check only for the words it ran.
                val merged = op.content?.let { c -> made(c, into, successor, sources, stamp) } ?: successor.copy(sources = sources, updatedAt = stamp)
                // New words archive the successor as it was too: what it said stays in the workspace.
                val archived = olds + (if (op.content != null) listOf(successor) else emptyList())
                view.copy(
                    book = book.copy(
                        entries = book.entries.filter { it.id !in gone }.map { if (it.id == into) merged else it },
                        forwards = book.forwards + gone.associateWith { into },
                    ),
                    archive = view.archive + archived.map { Archived(it, sleep, into, now) },
                    checks = op.records.fold(view.checks) { all, r -> BrainChecks.put(all, r) },
                )
            }
            SleepOp.REWORD -> {
                val id = raw(op.ids.single())
                val p = book.entry(id) ?: error("p:$id is gone")
                val c = op.content ?: error("a reword carries its words")
                val sources = (p.sources + c.sources).distinctBy { it.ref.trim().lowercase() }
                view.copy(
                    book = book.with(made(c, id, p, sources, maxOf(p.updatedAt, c.updatedAt))),
                    archive = view.archive + Archived(p, sleep, id, now),
                    checks = op.records.fold(view.checks) { all, r -> BrainChecks.put(all, r) },
                )
            }
            SleepOp.DISTIL -> {
                val at = view.guide.indexOf(op.guideBefore.firstOrNull() ?: error("a distil names the entries it replaces"))
                if (at < 0 || op.guideBefore.any { it !in view.guide }) error("the guide's entries changed since")
                val newIds = op.guideAfter.map(BrainItems::guideId).toSet()
                // Each old entry forwards to the one that carries it — never to "the label" — and each new one carries something.
                for (old in op.guideBefore) {
                    val to = op.guideForwards[BrainItems.guideId(old)] ?: error("“${old.take(40)}” is carried by no new entry")
                    if (to !in newIds) error("“${old.take(40)}” forwards to an entry that is not written")
                }
                if (newIds.any { it !in op.guideForwards.values }) error("a new entry carries none of the old")
                // GuideRewrite's floor: a label's words never cut below a tenth.
                if (op.guideAfter.sumOf { it.length } * 10 < op.guideBefore.sumOf { it.length }) error("the label would keep under a tenth of its words")
                val rest = view.guide.filter { it !in op.guideBefore }
                view.copy(
                    guide = rest.take(at) + op.guideAfter + rest.drop(at),
                    marks = view.marks.copy(guideForwards = view.marks.guideForwards + op.guideForwards),
                )
            }
            else -> error("Sleep has no op called ${op.kind}")
        }
    }

    /** Ai's words as an entry: its id, every source carried, and the check kept only when it ran these very words. */
    private fun made(c: Play, id: String, was: Play, sources: List<Source>, stamp: Long): Play {
        val words = c.copy(id = id, sources = sources, updatedAt = stamp, check = null, confidence = was.confidence)
        return words.copy(check = was.check?.takeIf { it.entry.isBlank() || it.entry == LinePrint.of(words) })
    }

    /** [view] with [op] taken back: a cooled item warm again; a merge's originals back by id, whole, and their forwards gone. */
    fun undo(view: BrainView, op: SleepOp): Result<BrainView> = runCatching {
        when (op.kind) {
            SleepOp.COOL -> view.copy(marks = view.marks.copy(cold = view.marks.cold - op.ids.toSet()))
            // Only what the restate replaced comes back, and only where no newer record has come since (the review of 7e31419e).
            SleepOp.RESTATE -> view.copy(checks = view.checks.filterNot { it in op.records } + unsuperseded(view, op))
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
                    archive = view.archive.filterNot { a -> (a.play.id in gone || (op.content != null && a.play.id == into)) && a.into == into },
                    checks = view.checks.filterNot { it in op.records } + unsuperseded(view, op),
                )
            }
            SleepOp.REWORD -> {
                val id = raw(op.ids.single())
                val was = op.before.single()
                // Never over a later edit or a new check (the review of 7e31419e): the entry must read as the Keep left it.
                val c = op.content ?: error("a reword carries its words")
                val left = made(c, id, was, (was.sources + c.sources).distinctBy { it.ref.trim().lowercase() }, maxOf(was.updatedAt, c.updatedAt))
                if (view.book.entry(id) != left) error("p:$id changed since it was kept: undo it by hand, or keep it")
                view.copy(
                    book = view.book.with(was),
                    archive = view.archive.filterNot { it.play == was && it.into == id },
                    checks = view.checks.filterNot { it in op.records } + unsuperseded(view, op),
                )
            }
            SleepOp.DISTIL -> {
                val at = view.guide.indexOf(op.guideAfter.firstOrNull() ?: error("nothing to undo"))
                if (at < 0 || op.guideAfter.any { it !in view.guide }) error("the distilled entries changed since")
                val rest = view.guide.filter { it !in op.guideAfter }
                view.copy(
                    guide = rest.take(at) + op.guideBefore + rest.drop(at),
                    marks = view.marks.copy(guideForwards = view.marks.guideForwards - op.guideForwards.keys),
                )
            }
            else -> error("Sleep has no op called ${op.kind}")
        }
    }

    /** [op]'s records from before, less any whose item and kind has a newer record since that is not [op]'s own. */
    private fun unsuperseded(view: BrainView, op: SleepOp): List<BrainCheck> {
        val newer = view.checks.filter { it !in op.records }.map { it.item to it.kind }.toSet()
        return op.recordsBefore.filter { it !in view.checks && (it.item to it.kind) !in newer }
    }

    /** `p:line-3` → `line-3`. */
    fun raw(id: String): String = id.removePrefix("p:")

    private fun order(p: Play, before: List<Play>): Int = p.id.substringAfterLast('-').toIntOrNull() ?: (100_000 + before.indexOfFirst { it.id == p.id })
}
