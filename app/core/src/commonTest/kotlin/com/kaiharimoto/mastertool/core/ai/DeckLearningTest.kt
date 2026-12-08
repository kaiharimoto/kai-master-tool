package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.ai.seminar.SeminarPaths
import com.kaiharimoto.mastertool.core.ai.code.CodePaths
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.exam.ExamLog
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalPaths
import com.kaiharimoto.mastertool.core.ai.report.ReportLog
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.duel.ai.ComboCodec
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Phase W, W.1a: one list of what Ai learned about a deck, every per-deck store's path in it. */
class DeckLearningTest {
    private val deck = "d-42"

    @Test
    fun everyPerDeckStoreIsInTheList() {
        // Every store that keeps a file a deck under ai/: a new one joins this list and DeckLearning, or this fails.
        val stores = listOf(
            AiMemory.path(MemoryKind.DECK, deck), AiMemory.path(MemoryKind.GUIDE, deck), GuideBook.path(deck), BookNotes.path(deck),
            BookSuggestions.path(deck), ReportLog.path(deck), ProposalPaths.of(deck), Ledger.path(deck), PlaybookPaths.of(deck), ExamLog.path(deck),
        )
        val listed = DeckLearning.paths(deck)
        stores.forEach { assertTrue(it in listed, "$it is not in DeckLearning.paths") }
        assertTrue("playbooks/d-42.md" in listed, "the playbook's words too")
        assertEquals(listed.size, listed.toSet().size)
        // Sleep's folder (W.3): marks, archive and sleep records, deleted whole.
        assertEquals(listOf(SleepPaths.dir(deck), CodePaths.dir(deck), SeminarPaths.dir(deck)), DeckLearning.folders(deck))
        assertTrue(SleepPaths.marks(deck).startsWith(SleepPaths.dir(deck) + "/") && SleepPaths.record(deck, 3).startsWith(SleepPaths.dir(deck) + "/"))
    }

    @Test
    fun everyUnfinishedSittingOfTheDeckGoesAndNoOtherDecks() {
        val names = listOf(
            ExamLog.sitting(deck, "c1"), ExamLog.sitting(deck, "c1", control = true), ExamLog.sitting(deck, control = true),
            ExamLog.oldSitting(deck), ExamLog.path(deck),
            ExamLog.sitting("d-4", "c1"), ExamLog.sitting("d-42x", "c1"), ExamLog.oldSitting("d-4"),
        ).map { it.substringAfterLast('/') }
        val gone = DeckLearning.paths(deck, names)
        listOf(ExamLog.sitting(deck, "c1"), ExamLog.sitting(deck, "c1", control = true), ExamLog.sitting(deck, control = true), ExamLog.oldSitting(deck))
            .forEach { assertTrue(it in gone, "$it stays behind") }
        listOf(ExamLog.sitting("d-4", "c1"), ExamLog.sitting("d-42x", "c1"), ExamLog.oldSitting("d-4"))
            .forEach { assertFalse(it in gone, "$it is another deck's") }
    }

    @Test
    fun aCopyTakesWhatItAlwaysTookAndForgetEverythingForgetsExams() {
        val carried = DeckLearning.carried("a", "b").map { it.first }
        assertEquals(
            listOf(
                AiMemory.path(MemoryKind.GUIDE, "a"), GuideBook.path("a"), BookNotes.path("a"), BookSuggestions.path("a"), ReportLog.path("a"), Ledger.path("a"),
                PlaybookPaths.of("a"), "playbooks/a.md",
            ),
            carried,
        )
        assertFalse(ExamLog.path("a") in carried, "an exam measured the deck itself")
        assertTrue(ExamLog.DIR in DeckLearning.FORGOTTEN && "playbooks" in DeckLearning.FORGOTTEN && "evidence" in DeckLearning.FORGOTTEN)
        assertTrue(ProposalPaths.FOLDER in DeckLearning.FORGOTTEN && "crews" in DeckLearning.FORGOTTEN)
        assertEquals(listOf("duel/" + ComboCodec.path(deck)), DeckLearning.outside(deck), "Ai's combos for the deck go with it")
    }
}
