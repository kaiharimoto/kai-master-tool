package com.kaiharimoto.mastertool.core.ai.crew

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * G1 (IMPROVEMENTS #1, #12, #14): a crew keeps going until its work is done, not until its root says so — bounded by the
 * budget, a no-change stop and a cap, and never after the person's Stop.
 */
class CrewCarryOnTest {
    private val parts = listOf("Chapter 1: openings", "Chapter 2: the matchup")

    private fun next(
        plan: List<String> = emptyList(),
        outOfSteps: Boolean = false,
        budgetLeft: Boolean = true,
        stopped: Boolean = false,
        failed: Boolean = false,
        changes: Long = 0,
        memo: CrewCarryOn.Memo = CrewCarryOn.Memo(),
        parts: List<String> = this.parts,
        writes: Boolean = true,
        timed: Boolean = true,
    ) = CrewCarryOn.next(parts, plan, outOfSteps, budgetLeft, stopped, failed, changes, memo, writes, timed)

    @Test
    fun anOpenPartIsCuedAndADoneOneIsNot() {
        val cue = assertIs<CrewCarryOn.Next.Cue>(next(plan = CrewCarryOn.seed(parts)))
        assertTrue(cue.words.startsWith(CrewCarryOn.LEAD) && "Chapter 1: openings" in cue.words, cue.words)
        assertEquals(1, cue.memo.cues)
        // Both parts marked done in the plan: the run ends, its work done.
        val done = listOf("[x] Chapter 1: openings — written", "[x] chapter 2: THE MATCHUP")
        assertEquals(CrewCarryOn.Next.End(), next(plan = done, changes = 1))
        // One left: that one is cued.
        val one = assertIs<CrewCarryOn.Next.Cue>(next(plan = listOf("[x] Chapter 1: openings")))
        assertTrue("Chapter 2" in one.words && "Chapter 1" !in one.words, one.words)
        // Dropping a part from the plan never marks it done.
        assertIs<CrewCarryOn.Next.Cue>(next(plan = emptyList()))
    }

    @Test
    fun aPartIsDoneOnlyByItsOwnItem() {
        // B417: a finished item that only holds the part's words ended the crew with the part never begun.
        for (item in listOf("[x] Read the siding notes", "[x] Siding notes read", "[x] Siding: read the notes", "[x] Decide on siding", "[x] Sidings")) {
            assertEquals(listOf("Siding"), CrewCarryOn.open(listOf("Siding"), listOf(item)), item)
        }
        for (item in listOf("[x] Siding", "[X]  siding.", "[x] Siding \u2014 three plans written", "[x] Siding - done", "[x] Siding (three plans)", "[x] 2. Siding", "[x] **Siding**")) {
            assertEquals(emptyList(), CrewCarryOn.open(listOf("Siding"), listOf(item)), item)
        }
        // A part with a dash of its own is still its whole self.
        assertEquals(listOf("Siding - going second"), CrewCarryOn.open(listOf("Siding - going second"), listOf("[x] Siding")))
        // Where one part begins as another does, an item is the one's it says the most of, and no other's.
        val two = listOf("Siding", "Siding - going second", "Siding (side in)")
        assertEquals(listOf("Siding", "Siding (side in)"), CrewCarryOn.open(two, listOf("[x] Siding - going second")))
        assertEquals(listOf("Siding", "Siding (side in)"), CrewCarryOn.open(two, listOf("[x] Siding - going second (three swapped)")))
        assertEquals(listOf("Siding - going second", "Siding (side in)"), CrewCarryOn.open(two, listOf("[x] Siding - done")))
        // A part numbered by whoever wrote it, and one that is no word at all.
        assertEquals(emptyList(), CrewCarryOn.open(listOf("2. Siding", "???"), listOf("[x] Siding", "[x] ???")))
        assertTrue("in its own words" in assertIs<CrewCarryOn.Next.Cue>(next()).words)
    }

    @Test
    fun theRootsOwnPlanKeepsItGoingWithoutParts() {
        assertIs<CrewCarryOn.Next.Cue>(next(parts = emptyList(), plan = listOf("[x] Read the deck", "[>] Write the guide")))
        assertEquals(CrewCarryOn.Next.End(), next(parts = emptyList(), plan = listOf("[x] Read the deck"), changes = 1))
    }

    /** B1399: a night's swarm with no list ended at its first answer, and one that ticked its own with nothing written, both as done. */
    @Test
    fun aSwarmIsNotDoneByItsFirstAnswerNorByItsOwnTicks() {
        for (changes in listOf(0L, 4L)) for (plan in listOf(emptyList(), listOf("[x]", " "))) {
            val cue = assertIs<CrewCarryOn.Next.Cue>(next(parts = emptyList(), plan = plan, changes = changes))
            assertTrue("You have no plan" in cue.words, cue.words)
            assertIs<CrewCarryOn.Next.Cue>(next(parts = emptyList(), plan = plan, changes = changes, writes = false))
        }
        val ticked = listOf("[x] Read the deck", "[x] Write the guide")
        val cue = assertIs<CrewCarryOn.Next.Cue>(next(parts = emptyList(), plan = ticked))
        assertTrue("nothing was written" in cue.words, cue.words)
        // One that only looks writes nothing, and has done what it ticks.
        assertEquals(CrewCarryOn.Next.End(), next(parts = emptyList(), plan = ticked, writes = false))
        // A lesson's crew has no budget to use: it is over with its answer, as it was.
        for (plan in listOf(emptyList(), ticked)) assertEquals(CrewCarryOn.Next.End(), next(parts = emptyList(), plan = plan, timed = false))
        // It is asked three times, and then its end says why; with its time over it is asked no more.
        var memo = CrewCarryOn.Memo()
        repeat(CrewCarryOn.NO_CHANGE) { memo = assertIs<CrewCarryOn.Next.Cue>(next(parts = emptyList(), memo = memo)).memo }
        assertTrue("changed nothing" in assertIs<CrewCarryOn.Next.End>(next(parts = emptyList(), memo = memo)).reason)
        assertEquals(CrewCarryOn.SPENT, assertIs<CrewCarryOn.Next.End>(next(parts = emptyList(), budgetLeft = false)).reason)
    }

    @Test
    fun aNightBeginsOnANightsMinutes() {
        assertEquals(480, CrewForm.minutesFor(RunProfile.OVERNIGHT))
        assertEquals("480", CrewForm.chosen("30", from = RunProfile.LOOK_ONLY, to = RunProfile.OVERNIGHT))
        assertEquals("30", CrewForm.chosen("480", from = RunProfile.OVERNIGHT, to = RunProfile.STUDY))
        assertEquals("480", CrewForm.chosen(" ", from = RunProfile.STUDY, to = RunProfile.OVERNIGHT))
        assertEquals("90", CrewForm.chosen("90", from = RunProfile.STUDY, to = RunProfile.OVERNIGHT), "what the person typed is theirs")
    }

    @Test
    fun outOfRoundsWithBudgetLeftCarriesOn() {
        val cue = assertIs<CrewCarryOn.Next.Cue>(next(parts = emptyList(), outOfSteps = true))
        assertTrue("ran out of rounds" in cue.words, cue.words)
    }

    @Test
    fun neverAfterAStopAnErrorOrTheBudget() {
        val open = CrewCarryOn.seed(parts)
        // Each said in the crew's log as why the run ended (G1), never put up to Claude as cut short.
        assertEquals(CrewCarryOn.Next.End(reason = CrewCarryOn.STOPPED), next(plan = open, stopped = true))
        assertEquals(CrewCarryOn.Next.End(reason = CrewCarryOn.FAILED), next(plan = open, failed = true))
        assertEquals(CrewCarryOn.Next.End(reason = CrewCarryOn.SPENT), next(plan = open, budgetLeft = false))
    }

    @Test
    fun cuesThatChangeNothingStop() {
        val open = CrewCarryOn.seed(parts)
        var memo = CrewCarryOn.Memo()
        // The first cue, then two more with nothing written, started or ended between them.
        repeat(CrewCarryOn.NO_CHANGE) {
            memo = assertIs<CrewCarryOn.Next.Cue>(next(plan = open, changes = 5, memo = memo)).memo
        }
        val end = assertIs<CrewCarryOn.Next.End>(next(plan = open, changes = 5, memo = memo))
        assertTrue("changed nothing" in end.why!!, end.why)
        assertEquals(end.why, end.reason, "the log keeps the same words")
        // Something written since: it goes on.
        assertIs<CrewCarryOn.Next.Cue>(next(plan = open, changes = 6, memo = memo))
        // An undo and the same write again are no rise (the second review, L9): the memo keeps the most it has been.
        var m = assertIs<CrewCarryOn.Next.Cue>(next(plan = open, changes = 6)).memo
        m = assertIs<CrewCarryOn.Next.Cue>(next(plan = open, changes = 5, memo = m)).memo
        m = assertIs<CrewCarryOn.Next.Cue>(next(plan = open, changes = 6, memo = m)).memo
        assertIs<CrewCarryOn.Next.End>(next(plan = open, changes = 5, memo = m))
        // And never past the cap, however much changes.
        val capped = assertIs<CrewCarryOn.Next.End>(next(plan = open, changes = 99, memo = CrewCarryOn.Memo(cues = CrewCarryOn.CUES_MAX)))
        assertTrue("${CrewCarryOn.CUES_MAX} cues" in capped.why!!)
    }

    @Test
    fun aProfilesPartsAndRoundsAreItsOwnAndBounded() {
        val p = RunProfile.preset(RunProfile.OVERNIGHT).copy(parts = listOf(" a ", "a", "", "b".repeat(500))).sanitised()
        assertEquals(listOf("a", "b".repeat(RunProfile.PART_MAX)), p.parts)
        assertEquals(200, p.rootRounds)
        assertEquals(24, RunProfile.preset(RunProfile.LOOK_ONLY).rootRounds)
        assertEquals(RunProfile.ROOT_STEPS_MAX, p.copy(rootSteps = 10_000).sanitised().rootSteps)
        // More rounds is never a narrowing.
        assertTrue(!RunProfile.preset(RunProfile.OVERNIGHT).narrows(RunProfile.preset(RunProfile.OVERNIGHT).copy(rootSteps = 24)))
        assertNull(RunProfile.preset(RunProfile.LOOK_ONLY).parts.firstOrNull())
    }

    @Test
    fun whyARunEndedIsKeptInTheCrewsLogAndReadBack() {
        // The new field is left out when empty, so an older build reads the line as it did; a line written before reads as none.
        val old = """{"seq":4,"at":10,"from":"root","kind":"root-idle"}"""
        assertNull(CrewLog.read(old).single().why)
        val said = CrewEntry(5, 20, CrewEntry.SUPERVISOR, kind = CrewEntry.BUDGET, text = "The crew's run is over.", state = CrewEntry.OVER, why = CrewCarryOn.DONE)
        val back = CrewLog.read(CrewLog.line(said)).single()
        assertEquals(CrewCarryOn.DONE, back.why)
        assertEquals(CrewCarryOn.DONE, CrewFold.fold(listOf(back)).overWhy)
        assertTrue("why" !in CrewLog.line(said.copy(why = null)))
    }
}
