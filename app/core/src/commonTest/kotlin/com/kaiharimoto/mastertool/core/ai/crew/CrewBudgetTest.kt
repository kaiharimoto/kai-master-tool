package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolTier
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Phase O, O.2: the person's budget, held by the engine in code — the stops fire on the clock, on dollars and on the
 * plan's share, the one question parks the crew, a stop cuts off a task that will not stop with what it wrote, and a
 * profile never gives more than the person's own settings.
 */
class CrewBudgetTest {
    private fun TestScope.engine(
        budget: RunBudget,
        planAtStart: Double? = null,
        planNow: suspend () -> Double? = { null },
        ask: suspend (String) -> Boolean = { true },
        atOnce: Int = 4,
        profile: RunProfile? = null,
    ) = CrewEngine(
        "c1", backgroundScope, CrewBounds(), now = { testScheduler.currentTime }, atOnce = { atOnce },
        budget = CrewBudget(budget, started = testScheduler.currentTime, planAtStart = planAtStart),
        planNow = planNow, ask = ask, profile = profile,
    )

    /** A tool call whose refusal for a spent budget is read as a tool's error, as the loop reads it; a cancellation goes on up. */
    private suspend fun refusedOr(call: suspend () -> Unit) {
        try {
            call()
        } catch (_: IllegalStateException) {
        }
    }

    /** A model that ignores every word about its budget: it calls tools and spends until it is cut. */
    private suspend fun stubborn(w: CrewEngine.Work, cost: Double?): CrewEngine.Outcome {
        var i = 0
        while (true) {
            i++
            refusedOr { w.tool { delay(10_000) } }
            w.draft("what I found by round $i")
            w.spent(Usage(input = 1_000, output = 100, costUsd = cost))
        }
    }

    /** A model that, told its budget is spent, writes its report in one more round and ends. */
    private suspend fun polite(w: CrewEngine.Work, cost: Double?): CrewEngine.Outcome {
        while (w.limited == null) {
            refusedOr { w.tool { delay(10_000) } }
            w.spent(Usage(input = 1_000, output = 100, costUsd = cost))
        }
        w.spent(Usage(input = 1_000, output = 200, costUsd = cost))
        return CrewEngine.Outcome("my report, written after the stop")
    }

    @Test
    fun theClockStopsATaskThatWillNotStopWithWhatItWrote() = runTest {
        var asked = 0
        val e = engine(RunBudget(RunBudget.CLOCK, minutes = 1), ask = { asked++; true })
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { stubborn(it, null) }.task!!
        val v = e.wait(listOf(id), all = true, timeoutMs = 10 * 60_000).single()
        assertEquals(TaskState.DONE, v.state, v.why)
        assertTrue(v.report.startsWith("what I found by round"), v.report)
        assertEquals(1, asked, "asked once, at four fifths")
        val s = e.snapshot()
        assertEquals("Its budget of 1 minutes is spent.", s.limit)
        assertTrue(testScheduler.currentTime < 60_000 + CrewBudget.GRACE_MS + 30_000, "cut within its grace: ${testScheduler.currentTime}")
        // Nothing more is started once it is spent.
        assertNotNull(e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "more", null, "api") { CrewEngine.Outcome("x") }.refused)
    }

    @Test
    fun aTaskThatListensEndsWithItsOwnReport() = runTest {
        val e = engine(RunBudget(RunBudget.DOLLARS, dollars = 1.0))
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { polite(it, 0.25) }.task!!
        val v = e.wait(listOf(id), all = true, timeoutMs = 10 * 60_000).single()
        assertEquals(TaskState.DONE, v.state)
        assertEquals("my report, written after the stop", v.report)
        assertTrue(e.snapshot().spent.costUsd!! >= 1.0)
        // The report's turn after the stop is counted apart, to be said beside the stop.
        assertEquals(200L, e.snapshot().overrun.output)
    }

    @Test
    fun thePersonsNoAtFourFifthsStopsItAndTheCrewIsParkedWhileAsked() = runTest {
        var toolsWhileAsking = 0
        var asking = false
        val e = engine(RunBudget(RunBudget.DOLLARS, dollars = 1.0), ask = {
            asking = true
            delay(30_000)
            asking = false
            false
        })
        val ids = (1..2).map { n ->
            e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig $n", null, "api") { w ->
                while (w.limited == null) {
                    refusedOr { w.tool { if (asking) toolsWhileAsking++; delay(1_000) } }
                    w.spent(Usage(input = 1, costUsd = 0.15))
                }
                CrewEngine.Outcome("stopped politely")
            }.task!!
        }
        val ended = e.wait(ids, all = true, timeoutMs = 10 * 60_000)
        assertTrue(ended.all { it.state == TaskState.DONE }, "$ended")
        assertEquals(0, toolsWhileAsking, "no tool starts while the person is asked")
        val limit = e.snapshot().limit!!
        assertTrue(limit.startsWith("The person stopped it at"), limit)
        // A call already under way when the question came finishes; nothing more starts: at most one call a task after it.
        val log = e.entries.value
        val askedAt = log.indexOfFirst { it.kind == CrewEntry.BUDGET && it.state == CrewEntry.ASKED }
        assertTrue(askedAt >= 0)
        assertTrue(log.drop(askedAt).count { it.kind == CrewEntry.SPENT } <= ids.size, "${log.drop(askedAt).map { it.kind }}")
    }

    @Test
    fun aDollarBudgetThatCannotBeCountedIsSpent() = runTest {
        val e = engine(RunBudget(RunBudget.DOLLARS, dollars = 50.0))
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { polite(it, null) }.task!!
        e.wait(listOf(id), all = true, timeoutMs = 10 * 60_000)
        assertTrue("could not be worked out" in e.snapshot().limit!!, e.snapshot().limit)
    }

    @Test
    fun thePlansShareIsCountedFromWhereItBegan() = runTest {
        var plan = 40.0
        val e = engine(RunBudget(RunBudget.PLAN, planPercent = 10), planAtStart = 40.0, planNow = { plan })
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { w ->
            while (w.limited == null) {
                plan += 1.0
                refusedOr { w.tool { delay(1_000) } }
                w.spent(Usage(input = 1))
            }
            CrewEngine.Outcome("done at $plan")
        }.task!!
        val v = e.wait(listOf(id), all = true, timeoutMs = 10 * 60_000).single()
        assertEquals("done at 50.0", v.report)
        // With no reading, a plan budget is spent at once: fail closed.
        val blind = engine(RunBudget(RunBudget.PLAN, planPercent = 10), planAtStart = 40.0, planNow = { null })
        val b = blind.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { polite(it, null) }.task!!
        blind.wait(listOf(b), all = true, timeoutMs = 10 * 60_000)
        assertTrue("could not be read" in blind.snapshot().limit!!)
    }

    @Test
    fun aStopCancelsWhatIsStillWaitingItsTurn() = runTest {
        val e = engine(RunBudget(RunBudget.CLOCK, minutes = 1), atOnce = 1)
        val first = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "first", null, "plan") { polite(it, null) }.task!!
        val second = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "second", null, "plan") { CrewEngine.Outcome("never") }.task!!
        val ended = e.wait(listOf(first, second), all = true, timeoutMs = 10 * 60_000)
        assertEquals(TaskState.DONE, ended[0].state)
        assertEquals(TaskState.CANCELLED, ended[1].state)
    }

    @Test
    fun noBudgetIsNoStop() = runTest {
        val e = engine(RunBudget())
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { w ->
            repeat(20) { w.tool { delay(60_000) }; w.spent(Usage(input = 1)) }
            CrewEngine.Outcome("all twenty")
        }.task!!
        assertEquals("all twenty", e.wait(listOf(id), all = true, timeoutMs = 60 * 60_000).single().report)
        assertNull(e.snapshot().limit)
    }

    @Test
    fun theProfileIsTheLogsFirstEntryAndReadsBack() = runTest {
        val p = RunProfile.preset(RunProfile.STUDY, deck = "d1")
        val e = engine(RunBudget(), profile = p)
        e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { CrewEngine.Outcome("ok") }
        val first = e.entries.value.first()
        assertEquals(CrewEntry.PROFILE, first.kind)
        assertEquals(p, CrewFold.fold(e.entries.value).profile)
        assertEquals(p, CrewFold.fold(e.entries.value.map { CrewLog.read(CrewLog.line(it)).single() }, live = false).profile)
    }

    @Test
    fun aProfileNeverGivesMoreThanThePersonsSettings() {
        val free = RunProfile.preset(RunProfile.FREE_HAND)
        val strict = AiPrefs(tiers = TierPrefs(write = TierPrefs.OFF, outward = TierPrefs.ASK, destructive = TierPrefs.OFF))
        assertEquals(TierPrefs.OFF, free.policy(ToolTier.WRITE, strict, null))
        assertEquals(TierPrefs.ASK, free.policy(ToolTier.OUTWARD, strict, null))
        assertEquals(TierPrefs.OFF, free.policy(ToolTier.DESTRUCTIVE, strict, null))
        // And it makes an open-handed person's stricter.
        val open = AiPrefs(tiers = TierPrefs(TierPrefs.ALLOW, TierPrefs.ALLOW, TierPrefs.ASK), alwaysAllow = true)
        val look = RunProfile.preset(RunProfile.LOOK_ONLY)
        ToolTier.entries.filter { it != ToolTier.READ }.forEach { assertEquals(TierPrefs.OFF, look.policy(it, open, null), "$it") }
        assertEquals(TierPrefs.ALLOW, look.policy(ToolTier.READ, open, null))
        // Destructive is never Allow under a profile, whatever it says.
        val wild = RunProfile(tiers = TierCeiling(TierPrefs.ALLOW, TierPrefs.ALLOW, TierPrefs.ALLOW))
        assertEquals(TierPrefs.ASK, wild.policy(ToolTier.DESTRUCTIVE, open, null))
    }

    @Test
    fun aProfileFromAnywhereIsSafeToRun() {
        assertEquals(RunProfile.LOOK_ONLY, RunProfile.decode("not json").name)
        assertEquals(RunProfile.LOOK_ONLY, RunProfile.decode(null).name)
        val odd = RunProfile.decode("""{"name":"x","tiers":{"write":"yes please"},"writeEffects":"sure","parallel":99,"depth":0,"asks":"never","budget":{"kind":"dollars","dollars":-5},"later":"a newer build's key"}""")
        assertEquals(TierPrefs.OFF, odd.tiers.write)
        assertEquals(TierPrefs.OFF, odd.writeEffects)
        assertEquals(CrewBounds().atOnceApi, odd.parallel)
        assertEquals(1, odd.depth)
        assertEquals(RunProfile.WAIT, odd.asks)
        assertEquals(0.01, odd.budget.dollars)
        // No preset decides the engine: it carries the person's last choice.
        RunProfile.PRESETS.forEach { assertEquals(TierPrefs.ALLOW, RunProfile.preset(it, writeEffects = TierPrefs.ALLOW).writeEffects, it) }
        RunProfile.PRESETS.forEach { assertEquals(TierPrefs.ASK, RunProfile.preset(it).writeEffects, it) }
    }

    @Test
    fun onlyANarrowerProfileIsANarrowing() {
        val study = RunProfile.preset(RunProfile.STUDY, deck = "d1")
        val free = RunProfile.preset(RunProfile.FREE_HAND)
        assertTrue(study.narrows(free))
        assertFalse(free.narrows(study))
        assertTrue(RunProfile.preset(RunProfile.LOOK_ONLY).narrows(study))
        assertFalse(study.copy(budget = RunBudget(RunBudget.CLOCK, minutes = 600)).narrows(study))
        assertFalse(study.copy(resume = true).narrows(study))
    }
}
