package com.kaiharimoto.mastertool.core.ai.swarm.keep

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class KeepApplyTest {
    @Test
    fun aDraftNeverTouchesTheStoresBeforeKeep() {
        val book = Fx.book(Fx.line("line-3"))
        val d = Fx.draft(DraftCodec.add(Fx.line()))
        // Judging reads the store and leaves it as it is: the gates are pure.
        KeepGates.judge(d, Fx.context.copy(stored = book))
        assertEquals(1, book.entries.size)
        val applied = KeepApply.apply(book, d, 50L).getOrThrow()
        assertEquals(2, applied.book.entries.size)
        assertEquals(1, book.entries.size)
    }

    @Test
    fun anAddIsReBasedOnTheStoresNextId() {
        val book = Fx.book(Fx.line("line-9", title = "Taken meanwhile"))
        val applied = KeepApply.apply(book, Fx.draft(DraftCodec.add(Fx.line("line-9"))), 50L).getOrThrow()
        assertEquals("line-10", applied.ids["line-9"])
        assertEquals(11, applied.book.next)
    }

    @Test
    fun anUndoRestoresEveryEntry() {
        val kept = Fx.line("line-3")
        val book = Fx.book(kept)
        val d = Fx.draft(DraftCodec.add(Fx.line()), DraftCodec.edit(kept, kept.copy(body = kept.body + " Then set Welcome.")))
        val applied = KeepApply.apply(book, d, 50L).getOrThrow()
        val back = KeepApply.undo(applied.book, applied.undo).getOrThrow()
        assertEquals(book.entries, back.entries)
    }

    @Test
    fun anUndoNeverWritesOverALaterChange() {
        val book = Fx.book()
        val applied = KeepApply.apply(book, Fx.draft(DraftCodec.add(Fx.line())), 50L).getOrThrow()
        val id = applied.ids.values.single()
        val later = applied.book.with(applied.book.entry(id)!!.copy(title = "Edited by hand"))
        assertTrue(KeepApply.undo(later, applied.undo).isFailure)
    }

    @Test
    fun aReversedKeepFlagsWhatWasBuiltOnIt() {
        val kept = JournalEntry(1, 1, "c1", "d1", outcome = JournalOutcome.KEPT, items = listOf("p:line-10"))
        val built = JournalEntry(2, 2, "c1", "d2", outcome = JournalOutcome.KEPT, read = listOf("p:line-10"))
        val apart = JournalEntry(3, 3, "c1", "d3", outcome = JournalOutcome.KEPT, read = listOf("p:line-4"))
        assertEquals(listOf(2), KeepJournal.builtOn(listOf(kept, built, apart), 1))
    }
}
