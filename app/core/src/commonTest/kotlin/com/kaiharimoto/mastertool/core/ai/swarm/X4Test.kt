package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainView
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperVerdict
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Outcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Verdict
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Competency
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Reading
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class PlanAdmitTest {
    private val parts = listOf(Part("lines", Parts.LINES, "d", 1.0, "lines"), Part("matchup:a", Parts.MATCHUP, "a", 0.3, "vs a"))
    private fun call(s: String) = Json.parseToJsonElement(s).jsonObject

    @Test
    fun aPlannerCannotStartAGateAnExamOrEffects() {
        val a = PlanAdmit.admit(listOf(call("""{"items":[{"kind":"series","part":"lines","target":"line-1","why":"x"},{"kind":"exam","part":"lines","target":"line-1","why":"x"},{"kind":"effects","part":"lines","target":"line-1","why":"x"},{"kind":"teach-back","part":"lines","target":"line-1","why":"x"}]}""")),
            parts, setOf("line-1"), emptySet(), emptyMap())
        assertTrue(a.admitted.isEmpty())
        assertEquals(4, a.refused.size)
    }

    @Test
    fun anUnknownTargetIsRefused() {
        val a = PlanAdmit.admit(listOf(call("""{"items":[{"kind":"study-line","part":"lines","target":"line-404","why":"x"},{"kind":"study-line","part":"nope","target":"line-1","why":"x"}]}""")), parts, setOf("line-1"), emptySet(), emptyMap())
        assertTrue(a.admitted.isEmpty())
    }

    @Test
    fun aDuplicateOfTheQueueIsRefusedAndOnlyTheFirstCallIsRead() {
        val c = call("""{"items":[{"kind":"study-line","part":"lines","target":"line-1","why":"x"}]}""")
        assertTrue(PlanAdmit.admit(listOf(c), parts, setOf("line-1"), setOf("study-line" to "lines"), emptyMap()).admitted.isEmpty())
        assertEquals(1, PlanAdmit.admit(listOf(c, c), parts, setOf("line-1"), emptySet(), emptyMap()).admitted.size)
    }

    @Test
    fun anEstimateOnlyWhereNothingMeasures() {
        val measured = mapOf("lines" to Rating("lines", 0.2, 0.3, 0.4, Rating.MEASURED))
        val a = PlanAdmit.admit(listOf(call("""{"items":[],"ratings":[{"part":"lines","value":0.9,"why":"x"},{"part":"matchup:a","value":0.9,"why":"y"}]}""")), parts, emptySet(), emptySet(), measured)
        assertEquals(listOf("matchup:a"), a.estimates.map { it.part })
        assertEquals("lines", a.estimatesRefused.single().first)
    }
}

class GapBoardTest {
    @Test
    fun theWeakestIsTheLargestWeightedGap() {
        val parts = listOf(Part("a", Parts.MATCHUP, "a", 0.5, "vs a"), Part("b", Parts.MATCHUP, "b", 0.1, "vs b"))
        val board = GapBoard.compute(parts, mapOf("a" to Rating("a", 0.2, 0.3, 0.4, Rating.MEASURED)), emptyList())
        assertEquals("a", board.weakest(1).single().part.id)
        assertTrue("vs a" in board.words())
    }
}

class RegionalViewTest {
    @Test
    fun everyNumberHasItsSource() {
        val parts = listOf(Part("plan", Parts.PLAN, "d", 1.0, "the game plan"), Part("matchup:a", Parts.MATCHUP, "a", 0.3, "the matchup against Snake-Eye"))
        val r = Rating("plan", 0.6, 0.7, 0.8, Rating.MEASURED, listOf(Reading(Reading.CHECKED, 0.7, 0.6, 0.8, 9, "checks of 3 Dec")))
        val c = RegionalView.build(RegionalView.Input(
            "Labrynth",
            fromGames = RegionalView.Sourced(0.58, 0.49, 0.66, "your 31 logged games (Prep)"),
            fromSeries = RegionalView.Sourced(0.61, 0.55, 0.67, "series s-12"),
            exam = RegionalView.Sourced(0.4, 0.3, 0.5, ""),
            parts = parts, ratings = mapOf("plan" to r),
            readiness = mapOf("plan" to Competency.Readiness(true, true, true)),
            matchups = listOf(RegionalView.Matchup(parts[1], theirPlan = "They go first and end on Snake-Eyes Flamberge.", win = RegionalView.Sourced(0.5, 0.4, 0.6, ""))),
            chapters = mapOf("plan" to "The plan"),
        ))
        assertTrue(RegionalView.everyNumberHasItsSource(c))
        val text = c.toString()
        assertTrue("58 %" in text)
        assertTrue("40 %" !in text.substringBefore("Readiness"), "the exam with no source is not drawn")
        assertEquals(RegionalView.ID, RegionalView.into(null, c, "L").chapters.first().id)
    }
}

class SwarmRecheckTest {
    @Test
    fun theRecheckChangesNoWordsAndMakesNoChangeset() {
        val stale = Play("line-1", Play.Kind.LINE, "A")
        val view = BrainView(Playbook("d", listOf(stale, Play("line-2", Play.Kind.LINE, "B"))), states = mapOf("p:line-1" to BrainState.STALE, "p:line-2" to BrainState.CHECKED))
        val (ids, later) = SwarmRecheck.plan(view)
        assertEquals(listOf("p:line-1"), ids)
        assertEquals(0, later)
        // Its plan is ids, never an op: there is no changeset to make, and nothing in it can carry words.
        assertTrue(ids.all { it.startsWith("p:") })
    }
}

class EffectsBudgetTest {
    @Test
    fun theDaysBudgetAndThePersonsAskHoldIt() {
        val cards = (1..100).map { EffectsPlan.Card(it, "c$it", unblocks = it % 7) }
        val asked = (1..100).toSet()
        val b = EffectsBudget(perDay = 60, total = 80)
        assertEquals(60, EffectsPlan.next(cards, b, 0, 0, asked, allowed = true).size)
        assertEquals(20, EffectsPlan.next(cards, b, 0, 60, asked, allowed = true).size)
        assertEquals(0, EffectsPlan.next(cards, b, 60, 60, asked, allowed = true).size)
        assertTrue(EffectsPlan.next(cards, b, 0, 0, asked, allowed = false).isEmpty())
        assertTrue(EffectsPlan.next(cards, b, 0, 0, emptySet(), allowed = true).isEmpty(), "never a card the person did not ask for")
        assertEquals(6, EffectsPlan.next(cards, b, 0, 0, asked, allowed = true).first().unblocks)
    }
}

class TwoKeepersTest {
    @Test
    fun aSplitIsAHold() {
        assertEquals(Outcome.HOLD, KeeperVerdict.combine(listOf(Verdict(Outcome.KEEP, 5), Verdict(Outcome.UNDO, 5))).first)
        assertEquals(Outcome.HOLD, KeeperVerdict.combine(listOf(Verdict(Outcome.KEEP, 5), Verdict(Outcome.HOLD, 5))).first)
    }
}
