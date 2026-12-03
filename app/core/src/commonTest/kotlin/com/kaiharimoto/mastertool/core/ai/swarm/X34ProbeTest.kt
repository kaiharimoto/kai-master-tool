package com.kaiharimoto.mastertool.core.ai.swarm

import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeeperCalibration
import com.kaiharimoto.mastertool.core.ai.swarm.keep.Who
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Allocation
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Parts
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Rating
import com.kaiharimoto.mastertool.core.ai.swarm.rate.Reading
import com.kaiharimoto.mastertool.core.ai.swarm.rate.UnitResult
import kotlin.test.Test
import kotlin.test.assertTrue

/** The second review of the X.3/X.4 findings: its probes, kept as tests of the right behaviour. */
class X34ProbeTest {
    /** The unit kinds the desk runs (`SwarmScheduler.runnable`), not a test's own set. */
    private val runnable = setOf("study-line", "opponent-read", "matchup-study", "check")

    private fun sim(lanes: Int, cycles: Int, perCycle: Int, said: Int): List<List<Allocation.Choice>> {
        val parts = Parts.derive(Parts.Inputs("me", listOf(Parts.WebDeck("a", "A", 0.4), Parts.WebDeck("b", "B", 0.3), Parts.WebDeck("me", "Me", 0.3, mine = true)), chapters = listOf("ch1" to "plan")))
        val ratings = parts.associate { p ->
            val low = when (p.kind) { Parts.LINES -> 0.2; Parts.MATCHUP -> 0.1; else -> 0.3 }
            p.id to Rating(p.id, low, low + 0.1, low + 0.2, Rating.MEASURED, listOf(Reading(Reading.COVERAGE, low, low, low, 4, "x", 1)), 1)
        }
        val planned = listOf(Allocation.Planned("matchup:b", "matchup-study", "b"), Allocation.Planned("lines", "study-line", "x"))
        val results = ArrayList<UnitResult>()
        val out = ArrayList<List<Allocation.Choice>>()
        var t = 10L
        repeat(cycles) {
            val cyc = ArrayList<Allocation.Choice>()
            repeat(perCycle) {
                val i = Allocation.Inputs(
                    parts, ratings, results.toList(), planned = planned, runnable = runnable, writing = true,
                    moves = { p, k -> k != "check" || (p.kind == Parts.LINES && said > 0) }, cycleLanes = lanes,
                    starvedThisCycle = cyc.count { it.why == Allocation.FEWEST }, plannedThisCycle = cyc.count { it.why == Allocation.PLANNED },
                    chosenThisCycle = cyc.groupingBy { it.part }.eachCount(),
                )
                val got = Allocation.choose(i, lanes)
                cyc += got
                got.forEach { c -> results += UnitResult(c.partKind, c.unitKind, 1.0, 0.0, t++) }
            }
            out += cyc
        }
        return out
    }

    private fun varied(cycles: List<List<Allocation.Choice>>) {
        assertTrue(cycles.flatten().any { it.planner }, "the planner is chosen")
        assertTrue(cycles.flatten().any { it.why == Allocation.FEWEST }, "the fewest-read part gets its slot")
        // After the first cycle, every cycle's work is spread: three parts at least, and no one part and kind takes more than
        // two thirds of it (the heaviest part, the deck's own lines, may lead; it may not crowd the rest out, as it did 21 of 24).
        cycles.drop(1).forEach { cyc ->
            val top = cyc.groupingBy { it.part to it.unitKind }.eachCount().values.maxOrNull() ?: 0
            assertTrue(top * 3 <= cyc.size * 2, "no one part and kind takes more than two thirds of a cycle: $cyc")
            assertTrue(cyc.map { it.part }.distinct().size >= minOf(3, cyc.size), "at least three parts a cycle: $cyc")
        }
    }

    @Test fun oneLaneSeveralCycles() = varied(sim(1, 4, 6, said = 3))

    @Test fun twoLanesSeveralCycles() = varied(sim(2, 4, 3, said = 3))

    private fun kept(n: Int, outcome: JournalOutcome = JournalOutcome.KEPT) =
        JournalEntry(n, n.toLong(), "c1", "d$n", kind = "line", title = "Line $n", outcome = outcome, by = DecidedBy(keepers = listOf(Who("a", "openai", "gpt"))))

    @Test fun undoThenReKeepDoesNotPause() {
        val a = kept(1)
        val b = kept(2)
        var all = listOf(a, b)
        fun rev(of: JournalEntry, to: JournalOutcome) { all = all + KeepJournal.reversal(all, KeepJournal.standing(all)[of.draft]!!, to, "phone", "", 100L + all.size) }
        rev(a, JournalOutcome.UNDONE); rev(a, JournalOutcome.KEPT); rev(b, JournalOutcome.UNDONE); rev(b, JournalOutcome.KEPT)
        assertTrue(!KeeperCalibration.read(all, 0.85).first { it.cls.id == "own-play" }.paused)
    }

    @Test fun aRunOfAgreedHoldsNeverOutlivesAFall() {
        var all = (1..10).map { kept(it, JournalOutcome.HELD) }
        (1..10).forEach { k -> all = all + KeepJournal.agreement(all, all.first { it.n == k }, "phone", 200L + k, sampled = false) }
        val ks = (100..102).map { kept(it) }
        all = all + ks
        ks.forEach { e -> all = all + KeepJournal.reversal(all, e, JournalOutcome.UNDONE, "phone", "wrong", 300L + all.size) }
        assertTrue(KeeperCalibration.read(all, 0.85).first { it.cls.id == "own-play" }.paused)
    }

    @Test fun aKeptHoldThenReversalsPause() {
        var all = (1..10).map { kept(it, JournalOutcome.HELD) }
        (1..10).forEach { k -> all = all + KeepJournal.agreement(all, all.first { it.n == k }, "phone", 200L + k, sampled = false) }
        val h = kept(50, JournalOutcome.HELD)
        all = all + h
        all = all + KeepJournal.reversal(all, h, JournalOutcome.KEPT, "phone", "fine", 400L)
        val ks = (100..102).map { kept(it) }
        all = all + ks
        ks.forEach { e -> all = all + KeepJournal.reversal(all, e, JournalOutcome.UNDONE, "phone", "wrong", 500L + all.size) }
        assertTrue(KeeperCalibration.read(all, 0.85).first { it.cls.id == "own-play" }.paused)
    }

    @Test fun theSpotStaysUnderThePhone() {
        val day = (1..30).map { kept(it) }
        val shown = KeeperCalibration.sample(day, "c1", "2026-12-03", 5).map { it.n }
        val after = day + KeepJournal.agreement(day, day.first { it.n == shown.first() }, "phone", 500, sampled = true)
        val now = KeeperCalibration.sample(after, "c1", "2026-12-03", 5).map { it.n }
        assertTrue((now - shown.toSet()).isEmpty())
        // A Hold is never drawn: it asks the person, it decides nothing of the advisor's.
        val holds = (40..60).map { kept(it, JournalOutcome.HELD) }
        assertTrue(KeeperCalibration.sample(holds, "c1", "2026-12-03", 5).isEmpty())
    }
}
