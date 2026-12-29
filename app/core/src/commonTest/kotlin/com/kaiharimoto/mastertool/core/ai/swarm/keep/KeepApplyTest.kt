package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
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
        assertTrue(Regex("line-[0-9a-z]{5}-10").matches(applied.ids.getValue("line-9")), applied.ids.toString())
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

    @Test
    fun aHeldFromAFailedUndoKeepsItsUndoAndAKeepAgainIsRefused() {
        val book = Fx.book()
        val d = Fx.draft(DraftCodec.add(Fx.line()))
        val applied = KeepApply.apply(book, d, 5L).getOrThrow()
        val keptId = applied.ids.values.single()
        val edited = applied.book.with(applied.book.entry(keptId)!!.copy(body = "Edited by hand."))
        assertTrue(KeepApply.undo(edited, applied.undo).isFailure)
        val kept = JournalEntry(1, 1, "c1", "d1", outcome = JournalOutcome.KEPT, undo = applied.undo, items = applied.items)
        val held = KeepJournal.reversal(listOf(kept), kept, JournalOutcome.HELD, "desk", "could not undo cleanly", 9L, undo = kept.undo, items = kept.items)
        assertEquals(applied.undo, held.undo)
        // By id, not by words: the edited entry is still there, so a Keep again would write it twice and is refused.
        assertTrue(KeepApply.stillIn(edited, held.undo))
        assertTrue(KeepApply.stillIn(edited, KeepJournal.lastUndo(listOf(kept, held), "d1")))
        assertFalse(KeepApply.stillIn(book, held.undo))
    }

    @Test
    fun aKeepRecheckedSinceIsStillUndoneAndGoesWithItsCheck() {
        val book = Fx.book()
        val applied = KeepApply.apply(book, Fx.draft(DraftCodec.add(Fx.line())), 50L).getOrThrow()
        val id = applied.ids.values.single()
        // The app's re-check proves the kept line: its check, confidence and stamp move, its words do not.
        val checked = applied.book.with(applied.book.entry(id)!!.copy(
            check = com.kaiharimoto.mastertool.core.ai.playbook.Check("playbook_check", 70L), confidence = com.kaiharimoto.mastertool.core.ai.playbook.Play.Confidence.VERIFIED, updatedAt = 70L,
        ))
        assertTrue(KeepApply.landed(checked, applied.undo))
        val back = KeepApply.undo(checked, applied.undo).getOrThrow()
        assertEquals(book.entries, back.entries)
        // A change of the words is still never written over.
        val edited = checked.with(checked.entry(id)!!.copy(body = "Edited by hand"))
        assertTrue(KeepApply.undo(edited, applied.undo).isFailure)
    }

    /** What another hand makes of a kept entry is never taken for the Keep's own: its undo takes out only what the Keep set (B1366). */
    @Test
    fun anUndoIsOfWhatTheKeepSetAndACheckOnIt() {
        val book = Fx.book()
        val applied = KeepApply.apply(book, Fx.draft(DraftCodec.add(Fx.line())), 50L).getOrThrow()
        val kept = applied.book.entry(applied.ids.values.single())!!
        val checked = applied.book.with(kept.copy(check = Check("playbook_check", 70L), confidence = Play.Confidence.VERIFIED, updatedAt = 70L))
        val since = KeepApply.checkedSince(checked, applied.undo)
        assertEquals(checked.entry(kept.id), DraftCodec.play(since.single().after!!))
        assertEquals(book.entries, KeepApply.undo(checked, since).getOrThrow().entries)
        val edited = checked.with(kept.copy(body = "Edited by hand while it was checked"))
        assertEquals(applied.undo, KeepApply.checkedSince(edited, applied.undo))
        assertTrue(KeepApply.undo(edited, KeepApply.checkedSince(edited, applied.undo)).isFailure)
        assertEquals(applied.undo, KeepApply.checkedSince(null, applied.undo))
    }

    @Test
    fun landedReadsTheWholeEntryAnEditSet() {
        val kept = Fx.line("line-3")
        val applied = KeepApply.apply(Fx.book(kept), Fx.draft(DraftCodec.edit(kept, kept.copy(body = kept.body + " Then set Welcome."))), 50L).getOrThrow()
        assertTrue(KeepApply.landed(applied.book, applied.undo))
        val other = applied.book.with(applied.book.entry("line-3")!!.copy(cards = listOf("Another card")))
        assertFalse(KeepApply.landed(other, applied.undo), "the same title and words with other cards is not what the Keep wrote")
    }

    @Test
    fun anAddEditedSinceItLandedIsLandedAndNeverAppliedTwice() {
        val applied = KeepApply.apply(Fx.book(), Fx.draft(DraftCodec.add(Fx.line())), 50L).getOrThrow()
        val id = applied.ids.values.single()
        val edited = applied.book.with(applied.book.entry(id)!!.copy(body = "Edited by hand before the recovery"))
        assertTrue(KeepApply.landed(edited, applied.undo))
    }

    @Test
    fun thePersonsCorrectionsAreAlwaysOfferedAsConflicts() {
        val correction = com.kaiharimoto.mastertool.core.ai.playbook.Play(
            id = "principle-4", kind = com.kaiharimoto.mastertool.core.ai.playbook.Play.Kind.PRINCIPLE, title = "Your correction on lines, 2026-12-03 (mark 7)",
            body = "Ash does stop it at step 2.", sources = listOf(com.kaiharimoto.mastertool.core.ai.playbook.Source("the person, 2026-12-03", "steer:7")),
        )
        val d = Fx.draft(DraftCodec.add(Fx.line()))
        assertEquals(listOf("principle-4"), Conflicts.candidates(d, Fx.book(correction)).map { it.id })
    }
}
