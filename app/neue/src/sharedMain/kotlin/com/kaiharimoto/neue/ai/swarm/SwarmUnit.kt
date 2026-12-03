package com.kaiharimoto.neue.ai.swarm

import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Draft
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftCodec
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftRun
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DraftSource

/**
 * One unit of a campaign at work (Phase X, `X.md` §5.2), found by its crew's conversation: the host answers its writing tools
 * by adding to its [draft] — never the stores — and **it sees kept knowledge plus its own drafts, nothing else** ([overlay]).
 * Its checks run on the draft's entries and are kept beside the draft as [DraftRun]s, never as a `Check` on a stored entry.
 * Every change is saved at once through [save], so a stopped unit loses nothing it drafted.
 */
class SwarmUnit(
    val campaign: String,
    val unit: String,
    val deck: String,
    /** Its crew's conversation (`swarm-…`). */
    val conversation: String,
    /** Its job in the app's words: what the advisor is told it was asked. */
    val brief: String,
    start: Draft,
    private val save: (Draft) -> Unit,
    /** The draft as stored now, or null when it cannot be read. */
    private val reread: (Draft) -> Draft? = { null },
) {
    private val lock = Any()

    @Volatile
    var draft: Draft = start
        private set

    /** Set when the unit ends (or its wait timed out): a tool call still in flight writes nothing into its draft after. */
    @Volatile
    var frozen: Boolean = false
        private set

    fun freeze() = synchronized(lock) { frozen = true }

    private fun open() = check(!frozen) { "This Heavy Swarm unit has ended: nothing more is written into its draft." }

    /** The kept playbook [stored] with this unit's own ops on top: what its tools read and write from. */
    fun overlay(stored: Playbook): Playbook = synchronized(lock) {
        var b = stored
        draft.ops.forEach { op ->
            val p = DraftCodec.play(op.after) ?: return@forEach
            b = if (op.op == DraftOp.ADD) {
                val n = p.id.substringAfterLast('-').toIntOrNull() ?: b.next
                b.copy(entries = b.entries.filter { it.id != p.id } + p, next = maxOf(b.next, n + 1))
            } else {
                b.with(p)
            }
        }
        b
    }

    /**
     * The unit's write: [after] (its overlay with the write applied) against [stored], for the entries [changed]. Each is an
     * add when the store does not hold it, else an edit of the kept entry as it is now. [evidence] is what its numbers rest on.
     */
    fun drafted(stored: Playbook, after: Playbook, changed: List<String>, evidence: List<Evidence.Source>) = synchronized(lock) {
        open()
        var ops = draft.ops
        changed.forEach { id ->
            val now = after.entry(id) ?: return@forEach
            val kept = stored.entry(id)
            val op = if (kept == null || ops.any { it.id == id && it.op == DraftOp.ADD }) DraftCodec.add(now) else DraftCodec.edit(kept, now)
            ops = ops.filter { it.id != id } + op
        }
        val kinds = ops.mapNotNull { DraftCodec.play(it.after)?.kind?.word }.distinct()
        val kept = (draft.evidence + evidence.map { DraftSource(it.tool, it.input, it.content.take(SOURCE_CHARS)) }).distinct().takeLast(MOST_SOURCES)
        update(draft.copy(ops = ops, kind = kinds.singleOrNull() ?: kinds.firstOrNull().orEmpty(), evidence = kept))
    }

    /** A check that ran on the unit's entry [p]: kept beside the draft, by the entry's print. */
    fun ran(p: Play, ok: Boolean, verdict: String, words: String, check: Check?, at: Long) = synchronized(lock) {
        open()
        val n = (draft.runs.maxOfOrNull { it.n } ?: 0) + 1
        update(draft.copy(runs = draft.runs + DraftRun(n, "playbook_check", p.id, LinePrint.of(p), ok, verdict, words.take(600), check?.seed, at, check)))
    }

    /** Kept items its task was shown (`p:<id>`): recorded by the host, never as the model said. Its own adds are not kept items. */
    fun saw(ids: List<String>, stored: Playbook) = synchronized(lock) {
        if (frozen) return@synchronized
        val kept = ids.filter { stored.entry(it) != null }.map { "p:$it" }
        if (kept.isEmpty()) return@synchronized
        update(draft.copy(read = (draft.read + kept).distinct()))
    }

    /** What the task read from outside (Taint's sources), as the crew's review recorded them. */
    fun outside(sources: List<String>) = synchronized(lock) {
        // Capped as the evidence is (the independent review): each source's words, and how many are kept. One is enough to
        // taint the draft, so a cap never lifts its taint.
        val capped = sources.map { it.take(OUTSIDE_CHARS) }
        if (capped.isEmpty() || capped.all { it in draft.outside }) return@synchronized
        update(draft.copy(outside = (draft.outside + capped).distinct().take(MOST_SOURCES)))
    }

    internal fun update(d: Draft) {
        save(d)
        // What is on disk, never what was refused (the independent review): a settled draft is never replaced in memory either.
        draft = reread(d) ?: d
    }

    companion object {
        const val SOURCE_CHARS = 4_000
        const val MOST_SOURCES = 40
        const val OUTSIDE_CHARS = 300
    }
}
