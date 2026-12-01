package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The review of 7e31419e (6): an undo never writes over what changed since the Keep. */
class SleepUndoTest {
    private val was = Play("principle-1", Play.Kind.PRINCIPLE, "Go second into floodgates", body = "Old words.", sources = listOf(Source("chapter 1")), updatedAt = 1)
    private val words = was.copy(title = "Go second into floodgates", body = "New, plainer words.", updatedAt = 2)
    private val reword = SleepOp(1, SleepOp.REWORD, listOf("p:principle-1"), before = listOf(was), content = words, by = SleepOp.AI)

    @Test
    fun aRewordIsUndoneOnlyWhileItReadsAsKept() {
        val view = BrainView(Playbook("d", listOf(was), 2))
        val kept = SleepOps.apply(view, reword, 1).getOrThrow()
        // Untouched since: undone to the old words.
        assertEquals(was, SleepOps.undo(kept, reword).getOrThrow().book.entry("principle-1"))
        // The person edited it since: the undo is refused, the edit stands.
        val edited = kept.copy(book = kept.book.with(kept.book.entry("principle-1")!!.copy(body = "The person's own words.", updatedAt = 9)))
        val refused = SleepOps.undo(edited, reword)
        assertTrue(refused.isFailure && "changed since" in refused.exceptionOrNull()!!.message!!)
    }

    @Test
    fun aRestatesUndoNeverPutsBackWhatANewerRecordReplaced() {
        val old = BrainCheck("p:line-1", "line", "x", state = "measured", why = "old run", at = 1)
        val mine = old.copy(state = "contradicted", why = "the restate", at = 2)
        val restate = SleepOp(1, SleepOp.RESTATE, listOf("p:line-1"), records = listOf(mine), recordsBefore = listOf(old))
        val view = BrainView(Playbook("d", emptyList(), 1), checks = listOf(old))
        val kept = SleepOps.apply(view, restate, 1).getOrThrow()
        assertEquals(listOf(old), SleepOps.undo(kept, restate).getOrThrow().checks, "untouched: the old record back")
        // A newer run since: the undo takes only the restate's own record away, and never brings the old one back beside it.
        val newer = old.copy(state = "checked", why = "a run since", at = 5)
        val since = kept.copy(checks = kept.checks.filterNot { it == mine } + newer)
        assertEquals(listOf(newer), SleepOps.undo(since, restate).getOrThrow().checks)
    }
}
