package com.kaiharimoto.mastertool.core.ai.swarm.keep

import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import kotlin.test.Test
import kotlin.test.assertEquals

class KeepJournalTest {
    private fun e(n: Int, draft: String, o: JournalOutcome) = JournalEntry(n, n.toLong(), "c1", draft, outcome = o)

    @Test
    fun theJournalIsAppendOnly() {
        val a = e(1, "d1", JournalOutcome.KEPT)
        val b = e(2, "d2", JournalOutcome.REFUSED)
        val text = KeepJournal.line(a) + KeepJournal.line(b)
        assertEquals(listOf(a, b), KeepJournal.read(text))
        // A line that does not read is skipped, never the rest.
        assertEquals(listOf(a, b), KeepJournal.read(KeepJournal.line(a) + "not json\n" + KeepJournal.line(b)))
    }

    @Test
    fun aReversalIsANewEntry() {
        val a = e(1, "d1", JournalOutcome.KEPT)
        val all = listOf(a)
        val r = KeepJournal.reversal(all, a, JournalOutcome.UNDONE, "phone-1", "It loses to Ash.", 9L)
        assertEquals(2, r.n)
        assertEquals(1, r.reverses)
        assertEquals(JournalOutcome.UNDONE, KeepJournal.standing(all + r).getValue("d1").outcome)
        // The entry it reverses is as it was.
        assertEquals(a, (all + r).first())
    }

    @Test
    fun anAgreementIsNotADecision() {
        val a = e(1, "d1", JournalOutcome.KEPT)
        val ok = KeepJournal.agreement(listOf(a), a, "phone-1", 5L, sampled = true)
        assertEquals(a, KeepJournal.standing(listOf(a, ok)).getValue("d1"))
        assertEquals(mapOf(JournalOutcome.KEPT to 1), KeepJournal.counts(listOf(a, ok)))
    }

    @Test
    fun anOlderJournalLineStillReads() {
        // The shape X.1 wrote, held for every later version (OldDataTest holds it too).
        val line = """{"n":1,"at":5,"campaign":"c1","draft":"d1","outcome":"KEPT","by":{"keepers":[{"connection":"a","provider":"openai","model":"gpt-5.2"}]}}"""
        assertEquals(JournalOutcome.KEPT, KeepJournal.read(line).single().outcome)
    }

    /** B462: the app stopped between a Keep's intent and its save, and the next Keep was given the same id. */
    @Test
    fun anIdGivenToAnotherSinceWasNeverThisKeeps() {
        fun intent(n: Int, draft: String, vararg ids: String) = e(n, draft, JournalOutcome.WAITING).copy(reasons = listOf(KeepJournal.KEEPING), undo = ids.map { CrewWrite.EntryChange(it, null, "{}") })
        val first = intent(1, "d1", "principle-1")
        assertEquals(false, KeepJournal.givenAway(listOf(first, intent(2, "d2", "principle-2")), first))
        assertEquals(true, KeepJournal.givenAway(listOf(first, intent(2, "d2", "principle-1")), first))
        assertEquals(false, KeepJournal.givenAway(listOf(first, intent(2, "d1", "principle-1")), first), "its own, tried again")
    }

    /** B465: what the last line decided settles a draft whose own file never said so, but for the person's word on that very line. */
    @Test
    fun aDraftIsSettledByItsLastDecision() {
        val d = Draft("d1", campaign = "c1", unit = "u1", resource = "playbook:deck", state = DraftState.WAITING)
        val kept = e(2, "d1", JournalOutcome.KEPT)
        assertEquals(null, KeepJournal.settledBy(listOf(e(1, "d1", JournalOutcome.WAITING), e(3, "d2", JournalOutcome.KEPT)), d))
        assertEquals(kept, KeepJournal.settledBy(listOf(e(1, "d1", JournalOutcome.WAITING), kept, e(3, "d2", JournalOutcome.HELD)), d))
        val held = e(2, "d1", JournalOutcome.HELD)
        assertEquals(null, KeepJournal.settledBy(listOf(held), d.copy(decided = kept.copy(n = 0, reverses = 2))), "the person's Keep of it is to land")
        assertEquals(null, KeepJournal.settledBy(listOf(held, e(4, "d1", JournalOutcome.WAITING)), d))
    }
}
