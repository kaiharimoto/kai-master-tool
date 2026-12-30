package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRev
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookIds
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths

/**
 * A kept draft becoming knowledge (Phase X, `X.md` §5.9), as pure functions of the store: its ops applied to the playbook as
 * a tool's write would leave it — an add given the store's next id (re-based by code: the unit's overlay id may have been
 * taken meanwhile), an edit only over the revision it read — with the before and after of each entry kept as the journal
 * entry's undo, in the crew review's own shape (`CrewWrite.EntryChange`), so undoing it is `CrewReview.undoPlaybook`.
 * Nothing here touches a file; the desk writes the result under the campaign's claim.
 */
object KeepApply {
    data class Applied(
        val book: Playbook,
        /** Each op's id in the draft to its id in the store. */
        val ids: Map<String, String>,
        val undo: List<CrewWrite.EntryChange>,
    ) {
        /** The store's items it wrote, as the brain names them (`p:<id>`). */
        val items: List<String> get() = ids.values.map { "p:$it" }
    }

    /** [draft] applied to [book] at [now], or why not (an edit whose entry changed or left since the unit read it). */
    fun apply(book: Playbook, draft: Draft, now: Long): Result<Applied> {
        var b = book
        val ids = LinkedHashMap<String, String>()
        val undo = ArrayList<CrewWrite.EntryChange>()
        for (op in draft.ops) {
            val after = DraftCodec.play(op.after) ?: return Result.failure(IllegalStateException("${op.id} could not be read"))
            when (op.op) {
                DraftOp.ADD -> {
                    val id = PlaybookIds.of(after, b.next)
                    val play = after.copy(id = id, updatedAt = now)
                    b = b.copy(entries = b.entries + play, next = b.next + 1)
                    ids[op.id] = id
                    undo += CrewWrite.EntryChange(id, null, DraftCodec.encode(play))
                }
                DraftOp.EDIT -> {
                    val was = b.entry(op.id) ?: return Result.failure(IllegalStateException("${op.id} is no longer in the playbook"))
                    if (SleepRev.of(was) != op.rev) return Result.failure(IllegalStateException("${op.id} changed since the unit read it"))
                    val play = after.copy(id = was.id, updatedAt = now)
                    b = b.with(play)
                    ids[op.id] = was.id
                    undo += CrewWrite.EntryChange(was.id, DraftCodec.encode(was), DraftCodec.encode(play))
                }
                else -> return Result.failure(IllegalStateException("${op.op} is not a draft's op"))
            }
        }
        return Result.success(Applied(b, ids, undo))
    }

    /**
     * [undo] taken back from [now], or why not: each entry put back only if it still reads as the Keep left it — an entry
     * changed since is never written over (all or nothing), as the crew review undoes.
     */
    fun undo(now: Playbook, undo: List<CrewWrite.EntryChange>): Result<Playbook> {
        // A check run on a kept entry since (its proof, confidence and stamp) is no change of the person's or anyone's words
        // (the on-path review): the entry still reads as the Keep left it, and goes with its check.
        var book = now
        for (c in undo) {
            val want = c.after?.let(DraftCodec::play) ?: continue
            val have = book.entry(c.id) ?: continue
            if (have != want && same(have, want)) book = book.with(want)
        }
        return CrewReview.undoPlaybook(asWrite(now.deckId, undo), book)
    }

    /**
     * [undo] with each entry as [stored] holds it now where that is what the Keep set and a check run on it since; otherwise as
     * the Keep set it, so that what another hand made of it is never taken for the Keep's own, and never taken back with it.
     */
    fun checkedSince(stored: Playbook?, undo: List<CrewWrite.EntryChange>): List<CrewWrite.EntryChange> = undo.map { c ->
        val now = stored?.entry(c.id)
        val want = c.after?.let(DraftCodec::play)
        if (now != null && want != null && same(now, want)) c.copy(after = DraftCodec.encode(now)) else c
    }

    /** [a] and [b] the same entry but for what a check sets on it: its proof, its confidence and its stamp. */
    fun same(a: Play, b: Play): Boolean = bare(a) == bare(b)

    private fun bare(p: Play) = p.copy(check = null, confidence = Play.Confidence.STATED, updatedAt = 0)

    /**
     * Whether [undo]'s changes are in [stored] (the X.1 review): a Keep the app stopped between its save and its journal entry
     * is found by this at the draft's next judging, and journalled as kept — never applied twice. An entry is there when its
     * id holds the whole entry the Keep set — every field, its steps, cards, sources and matchup too (the on-path review) —
     * a check set on it since not counting against it ([same]). An add whose id is there with its kind is landed even when
     * edited since (the independent review): ids are never reused, so it is the Keep's own, and is never applied twice.
     */
    fun landed(stored: Playbook, undo: List<CrewWrite.EntryChange>): Boolean = undo.isNotEmpty() && undo.all { c ->
        val now = stored.entry(c.id)
        val want = c.after?.let(DraftCodec::play)
        now != null && want != null && (same(now, want) || (c.before == null && now.kind == want.kind))
    }

    /**
     * Whether every entry [undo] changed reads as the Keep set it, a check run on it since aside (B481). Stricter than [landed]: a
     * Keep that never came to the playbook leaves its id free, and somebody else's entry may have it.
     */
    fun stands(stored: Playbook, undo: List<CrewWrite.EntryChange>): Boolean = undo.isNotEmpty() && undo.all { c ->
        val now = stored.entry(c.id)
        val want = c.after?.let(DraftCodec::play)
        now != null && want != null && same(now, want)
    }

    /**
     * Whether any entry [undo] added is still in [stored] by its id (the X.1–X.3 review): an undo that failed — most often
     * because the person edited the kept entry — leaves it there, and keeping the draft again would write it twice. Read by
     * id, never by its words, since the words are what changed.
     */
    fun stillIn(stored: Playbook, undo: List<CrewWrite.EntryChange>): Boolean = undo.any { it.before == null && stored.entry(it.id) != null }

    /**
     * Whether any change of [undo] is still in [stored] (the on-path review): an add still there, or an edit whose entry does
     * not read as it was before. What a HELD row's undo by the person has to take out before it may say "undone".
     */
    fun leftIn(stored: Playbook, undo: List<CrewWrite.EntryChange>): Boolean = undo.any { c ->
        val now = stored.entry(c.id) ?: return@any false
        val was = c.before?.let(DraftCodec::play) ?: return@any true
        !same(now, was)
    }

    /** A draft whose undo was taken back, applied again on today's store (a reversed Undo, §5.7): the same as a first Keep. */
    fun again(book: Playbook, draft: Draft, now: Long): Result<Applied> = apply(book, draft, now)

    private fun asWrite(deck: String, undo: List<CrewWrite.EntryChange>) = CrewWrite(
        n = 0, task = "", role = "", tool = "", resource = "playbook:$deck", words = "", at = 0,
        path = PlaybookPaths.of(deck), kind = CrewWrite.PLAYBOOK, entries = undo,
    )
}
