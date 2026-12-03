package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Allocation
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Part
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** The X.3/X.4 review's findings, each held by a test where one can be written. */
class FindingsTest {
    private fun decided(n: Int, outcome: JournalOutcome = JournalOutcome.KEPT, keeper: Boolean = true, at: Long = n.toLong()) = JournalEntry(
        n, at, "c1", "d$n", kind = "line", title = "Line $n", outcome = outcome,
        by = if (keeper) DecidedBy(keepers = listOf(Who("a", "openai", "gpt"))) else DecidedBy(gate = "G1 Numbers"),
    )

    private val parts = listOf(
        Part("plan", Parts.PLAN, "d", 1.0, "plan"),
        Part("lines", Parts.LINES, "d", 1.0, "lines"),
        Part("decisions", Parts.DECISIONS, "d", 1.0, "decisions"),
    )

    @Test
    fun aKindThatCannotMoveItsPartIsNeverChosen() {
        val i = Allocation.Inputs(parts, emptyMap(), emptyList(), runnable = setOf("check"), writing = false, moves = { p, k -> k != "check" || p.kind == Parts.LINES })
        val chosen = Allocation.choose(i, 6)
        assertTrue(chosen.isNotEmpty())
        assertTrue(chosen.all { it.part == "lines" }, "a check goes only where there are lines to check: $chosen")
    }

    @Test
    fun theStarveShareIsTheCyclesNotEachCalls() {
        val i = Allocation.Inputs(parts, emptyMap(), emptyList(), runnable = setOf("chapter", "study-line", "study-decision"), cycleLanes = 10)
        val first = Allocation.choose(i, 1)
        assertEquals(Allocation.FEWEST, first.single().why)
        // The cycle's one starve lane is spent: the next call gives its lane by gain.
        val next = Allocation.choose(i.copy(starvedThisCycle = 1), 1)
        assertNotEquals(Allocation.FEWEST, next.single().why)
    }

    @Test
    fun theDaysSpotCheckStaysAsTheJournalGrowsAndHoldsOnlyKeepersDecisions() {
        val day = (1..30).map { decided(it) } + decided(31, JournalOutcome.REFUSED, keeper = false)
        val a = KeeperCalibration.sample(day, "c1", "2026-12-03", 3).map { it.n }
        assertTrue(31 !in KeeperCalibration.sample(day, "c1", "2026-12-03", 31).map { it.n }, "a gate's refusal is not the advisor's")
        // Ten more decisions later in the day: what was drawn from the first thirty stays, unless a newer one ranks above it.
        val later = day + (32..41).map { decided(it) }
        val b = KeeperCalibration.sample(later, "c1", "2026-12-03", 3).map { it.n }
        assertTrue(b.filter { it <= 31 }.all { it in a }, "$a then $b")
    }

    @Test
    fun keepingAHoldIsTheirDecisionNotADisagreement() {
        val holds = (1..2).map { decided(it, JournalOutcome.HELD) }
        val kept = holds.mapIndexed { k, h -> KeepJournal.reversal(holds, h, JournalOutcome.KEPT, "phone", "fine", 100L + k).copy(n = 10 + k) }
        val r = KeeperCalibration.read(holds + kept, 0.85).first { it.cls.id == "own-play" }
        assertEquals(0, r.reversedOfTen)
        assertTrue(!r.paused)
    }

    @Test
    fun heldUpIsDatedByItsOwnDecisions() {
        val all = listOf(decided(1, at = 100), decided(2, JournalOutcome.REFUSED, keeper = false, at = 900))
        assertEquals(100L, KeeperCalibration.heldUpAt(all, KeeperCalibration.Cls("own-play", false)))
    }

    @Test
    fun aRowsPrintCarriesItsStandingDecision() {
        val e = decided(3)
        val before = SwarmFeed.row(e, "own-play", false, e)
        val moved = SwarmFeed.row(e, "own-play", true, e.copy(n = 9, outcome = JournalOutcome.UNDONE))
        assertNotEquals(before.print, moved.print)
        // An older desk's row (no standing) keeps its print as it was.
        assertEquals(SwarmFeed.print(SwarmFeed.row(e, "own-play", false)), SwarmFeed.row(e, "own-play", false).print)
    }

    @Test
    fun classesAreACampaignsAndTheSampledFlagIsSigned() {
        val a = SwarmFeed.ClassCard("own-play", "w", true, campaign = "c1")
        val b = a.copy(campaign = "c2")
        assertNotEquals(SwarmFeed.print(a), SwarmFeed.print(b))
        val plain = RemoteMessage.SwarmReverse("c1", 3, "undo", "why", "p")
        assertNotEquals(RemoteMessages.approves(plain), RemoteMessages.approves(plain.copy(sampled = true)))
    }

    @Test
    fun aBlindSittingStopsWhenItsConnectionChanges() {
        assertEquals(null, BlindWork.pinRefusal("a", "m", "a", "m", "anthropic", "The exam"))
        assertTrue(BlindWork.pinRefusal("a", "m", "b", "m", "anthropic", "The exam") != null)
        assertTrue(BlindWork.pinRefusal("a", "m", "a", "m2", "anthropic", "The exam") != null)
        assertTrue(BlindWork.pinRefusal("a", "m", "a", "m", "codex", "The exam") != null)
    }
}
