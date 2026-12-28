package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.ToolTier
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.prefs.AiPrefs
import com.kaiharimoto.mastertool.core.prefs.TierCeiling
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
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

    /**
     * Overnight and a campaign's unit use their whole budget without asking, and stop at the budget itself. It goes by the preset's
     * name: Overnight saved under a name of the person's own is asked as the others are.
     */
    @Test
    fun overnightAndACampaignGoOnToTheirBudgetsEndWithoutAsking() = runTest {
        for (id in RunProfile.PRESETS + RunProfile.CAMPAIGN + "My nights") {
            val began = testScheduler.currentTime
            var asked = 0
            val e = engine(RunBudget(RunBudget.CLOCK, minutes = 10), ask = { asked++; delay(60_000); true }, profile = RunProfile.preset(if (id in RunProfile.PRESETS) id else RunProfile.OVERNIGHT).copy(name = id))
            val task = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { polite(it, null) }.task!!
            val v = e.wait(listOf(task), all = true, timeoutMs = 60 * 60_000).single()
            val alone = id == RunProfile.OVERNIGHT || id == RunProfile.CAMPAIGN
            assertEquals(if (alone) 0 else 1, asked, id)
            assertEquals(!alone, e.entries.value.any { it.state == CrewEntry.ASKED }, id)
            assertEquals("Its budget of 10 minutes is spent.", e.snapshot().limit, id)
            assertEquals("my report, written after the stop", v.report, id)
            // The minute the person took is none of the crew's, and one left alone never waited it.
            val took = testScheduler.currentTime - began - if (alone) 0 else 60_000
            assertTrue(took in 600_000..620_000, "$id: $took")
            e.close()
        }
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

    /**
     * O.2a's review, 2: a clock stop lands while a call is under way; that call's tools are refused, and the next call — the
     * report, its words after its use as AgentLoop emits them — is the task's report, not cut off.
     */
    @Test
    fun aClockStopMidCallKeepsTheReportThatFollows() = runTest {
        val e = engine(RunBudget(RunBudget.CLOCK, minutes = 1))
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { w ->
            var told = false
            while (!told) {
                delay(25_000) // the model's call, under way as the clock runs out
                w.spent(Usage(input = 100, output = 10))
                w.draft("still digging")
                try {
                    w.tool { delay(1_000) }
                } catch (_: IllegalStateException) {
                    told = true
                }
            }
            delay(5_000) // the report's call
            w.spent(Usage(input = 100, output = 50))
            w.draft("REPORT: two lists found")
            CrewEngine.Outcome("REPORT: two lists found")
        }.task!!
        val v = e.wait(listOf(id), all = true, timeoutMs = 10 * 60_000).single()
        assertEquals(TaskState.DONE, v.state, v.why)
        assertEquals("REPORT: two lists found", v.report)
    }

    /** A laptop asleep for a night in the middle of a swarm: the night is not work, so nothing is spent by it and nothing has stalled. */
    @Test
    fun aNightTheComputerSleptThroughIsNeitherWorkNorSilence() = runTest {
        var night = 0L
        val now = { testScheduler.currentTime + night }
        val e = CrewEngine(
            "c1", backgroundScope, CrewBounds(), now = now, budget = CrewBudget(RunBudget(RunBudget.CLOCK, minutes = 30), started = 0L), ask = { error("nobody is asked") },
        )
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { delay(9 * 60_000L); CrewEngine.Outcome("Three lanterns.") }.task!!
        delay(4 * 60_000L)
        night = 8 * 60 * 60_000L
        assertEquals("Three lanterns.", e.wait(listOf(id), all = true, timeoutMs = 60 * 60_000L).single().report)
        assertNull(e.limited)
        assertEquals(9 * 60_000L - CrewBudget.TICK_MS, CrewClock.worked(e.entries.value, now(), live = true), "all of it but the beat it fell asleep in")
        assertEquals(1, e.entries.value.count(CrewClock::leapt))
    }

    /** Stop ends the root's wait and its run at once, and either may be written first: the time worked is the same (`CrewFixtureTest`). */
    @Test
    fun aStopWritesTheRootsEndAndItsWaitsEndInEitherOrder() {
        fun log(vararg ends: Pair<String, Long>): List<CrewEntry> {
            val before = listOf(CrewEntry.ROOT to CrewEntry.ROOT_BUSY to 0L, "t1" to CrewEntry.STARTED to 2_000L, CrewEntry.ROOT to CrewEntry.ROOT_WAITING to 5_000L, "t1" to CrewEntry.WAITING to 9_000L)
            val after = listOf(CrewEntry.ROOT to CrewEntry.ROOT_BUSY to 40_000L, CrewEntry.ROOT to CrewEntry.ROOT_WAITING to 45_000L)
            return (before + ends.map { (kind, at) -> CrewEntry.ROOT to kind to at } + after).mapIndexed { i, (of, at) -> CrewEntry(i + 1, at, of.first, kind = of.second) }
        }
        fun worked(vararg ends: Pair<String, Long>) = CrewClock.worked(log(*ends), 60_000L, live = true)
        val idle = CrewEntry.ROOT_IDLE
        val woke = CrewEntry.ROOT_WOKE
        assertEquals(14_000L, worked(idle to 20_000L, woke to 20_000L))
        assertEquals(14_000L, worked(woke to 20_000L, idle to 20_000L))
        // Some milliseconds between them are the whole of what they can differ by.
        assertEquals(14_000L, worked(idle to 20_000L, woke to 20_003L))
        assertEquals(14_003L, worked(woke to 20_000L, idle to 20_003L))
    }

    /** O.2a's review, 3: a crew done early ends its run; its clock asks nothing and stops nothing later, and the root goes on. */
    @Test
    fun aCrewDoneEarlyEndsItsRunAndItsClockWithIt() = runTest {
        var asked = 0
        val e = engine(RunBudget(RunBudget.CLOCK, minutes = 30), ask = { asked++; true }, profile = RunProfile.preset(RunProfile.LOOK_ONLY))
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { delay(5 * 60_000); CrewEngine.Outcome("done early") }.task!!
        e.wait(listOf(id), all = true, timeoutMs = 10 * 60_000)
        e.rootDone()
        delay(31 * 60_000)
        assertEquals(0, asked)
        assertNull(e.snapshot().limit)
        assertTrue(e.snapshot().over)
        assertTrue(e.ended)
        assertNull(e.beforeRootTool(), "the root's tools are answered after the run is over")
        e.rootSpent(Usage(input = 1))
        assertNull(e.snapshot().limit)
    }

    @Test
    fun theRunEndsWhenTheLastAgentEndsAfterTheRootAnswered() = runTest {
        val e = engine(RunBudget(RunBudget.CLOCK, minutes = 30))
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { delay(60_000); CrewEngine.Outcome("ok") }.task!!
        e.rootDone()
        assertFalse(e.ended, "an agent still works")
        e.wait(listOf(id), all = true, timeoutMs = 10 * 60_000)
        delay(1_000)
        assertTrue(e.ended)
    }

    @Test
    fun aClosedCrewsClockStopsForGood() = runTest {
        var asked = 0
        val e = engine(RunBudget(RunBudget.CLOCK, minutes = 1), ask = { asked++; true })
        e.close()
        delay(10 * 60_000)
        assertEquals(0, asked)
        assertNull(e.snapshot().limit)
    }

    /** O.2a's review, 7b: time waiting on the person's answer is not work; the clock goes on from where it was. */
    @Test
    fun theClockWaitsWhileThePersonIsAsked() = runTest {
        val e = engine(RunBudget(RunBudget.CLOCK, minutes = 10), ask = { delay(60 * 60_000); true })
        val id = e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "dig", null, "api") { polite(it, null) }.task!!
        e.wait(listOf(id), all = true, timeoutMs = 3 * 60 * 60_000)
        val stopAt = e.entries.value.first { it.kind == CrewEntry.BUDGET && it.state == CrewEntry.STOPPED }.at
        assertTrue(stopAt >= 69 * 60_000L, "ten minutes of work and the hour waited: stopped at ${stopAt / 60_000} min")
        assertTrue(stopAt <= 71 * 60_000L, "stopped at ${stopAt / 60_000} min")
        val shown = e.snapshot()
        assertTrue(shown.pausedMs >= 59 * 60_000L, "the fold sees the wait too: ${shown.pausedMs}")
    }

    @Test
    fun theFormStartsOnlyWhatTheEngineCanHold() {
        fun f(kind: String, minutes: String = "30", dollars: String = "2", preset: String = RunProfile.LOOK_ONLY, deck: String? = "d1", brief: String = "dig") =
            CrewForm.Fields(brief, preset, kind, minutes, dollars, deck)
        // A plan's share has no reading: refused, never a crew with no budget (finding 1).
        assertNotNull(CrewForm.read(f(RunBudget.PLAN), priced = true, plan = false).refusal)
        // Blank or zero is refused, never quietly made 1 minute or a cent.
        listOf("", "0", "x").forEach { assertNotNull(CrewForm.read(f(RunBudget.CLOCK, minutes = it), true, false).refusal, it) }
        listOf("", "0", "-3", "NaN").forEach { assertNotNull(CrewForm.read(f(RunBudget.DOLLARS, dollars = it), true, false).refusal, it) }
        // Dollars only where the calls can be priced, and never on a plan (finding 5).
        assertNotNull(CrewForm.read(f(RunBudget.DOLLARS), priced = false, plan = false).refusal)
        assertNotNull(CrewForm.read(f(RunBudget.DOLLARS), priced = true, plan = true).refusal)
        assertEquals(2.0, CrewForm.read(f(RunBudget.DOLLARS), priced = true, plan = false).profile!!.budget.dollars)
        assertEquals(30, CrewForm.read(f(RunBudget.CLOCK), priced = false, plan = true).profile!!.budget.minutes)
        // Overnight (kai, 2026-12-01): admitted with minutes, refused with money or without a time; it assumes, resumes and
        // never deletes. Study needs a deck to be about; a crew needs a brief.
        val night = CrewForm.read(f(RunBudget.CLOCK, minutes = "480", preset = RunProfile.OVERNIGHT), true, false).profile!!
        assertEquals(480, night.budget.minutes)
        assertEquals(RunProfile.ASSUME, night.asks)
        assertTrue(night.resume)
        assertEquals(TierPrefs.OFF, night.tiers.destructive)
        assertNotNull(CrewForm.read(f(RunBudget.DOLLARS, preset = RunProfile.OVERNIGHT), true, false).refusal)
        assertNotNull(CrewForm.read(f(RunBudget.CLOCK, minutes = "", preset = RunProfile.OVERNIGHT), true, false).refusal)
        assertNotNull(CrewForm.read(f(RunBudget.CLOCK, preset = RunProfile.STUDY, deck = null), true, false).refusal)
        assertNotNull(CrewForm.read(f(RunBudget.CLOCK, brief = " "), true, false).refusal)
        assertEquals(listOf("deck:d1"), CrewForm.read(f(RunBudget.CLOCK, preset = RunProfile.STUDY), true, false).profile!!.scope)
    }

    /** O.2a's review: Study's scope held to what each tool declares it touches, never guessed from its keys. */
    @Test
    fun aChangeOutsideTheScopeIsRefused() {
        val study = RunProfile.preset(RunProfile.STUDY, deck = "d1")
        fun under(p: RunProfile, name: String, vararg kv: Pair<String, String>, open: String? = "d1", web: String? = "w1") =
            p.scopeRefusal(ScopeTargets.of(name, JsonObject(kv.associate { (k, v) -> k to JsonPrimitive(v) }), open, web))
        // The memory tool: only the deck's own notes and guide are the deck's.
        assertNotNull(under(study, "memory", "scope" to "user"))
        assertNotNull(under(study, "memory", "scope" to "agent"))
        assertNotNull(under(study, "memory", "scope" to "web"))
        assertNull(under(study, "memory", "scope" to "deck"))
        assertNull(under(study, "memory", "scope" to "guide"))
        // Settings, another deck, a web, an event, a world: outside it.
        assertNotNull(under(study, "set_setting", "key" to "theme", "value" to "ink"))
        assertNotNull(under(study, "edit_deck", "deck_id" to "d2"))
        assertNotNull(under(study, "edit_deck", open = "d2"), "another deck opened since")
        assertNotNull(under(study, "set_web_notes", "notes" to "x"))
        assertNotNull(under(study, "set_event", "name" to "Regional"))
        assertNotNull(under(study, "world_write", "path" to "a.js", "text" to "x"))
        assertNotNull(under(study, "new_deck", "name" to "copy"))
        assertNotNull(under(study, "edit_deck", open = null), "no deck open: nothing to be about")
        // Its own deck: allowed.
        assertNull(under(study, "playbook_write", "op" to "add"))
        assertNull(under(study, "edit_deck", "deck_id" to "open"))
        assertNull(under(study, "set_siding_plan", "deck_id" to "d1"))
        // A tool with no declaration is outside every scope but "*".
        assertNotNull(study.scopeRefusal(null))
        // Free hand is everything.
        val free = RunProfile.preset(RunProfile.FREE_HAND)
        listOf("set_setting", "memory", "world_write", "edit_deck").forEach { assertNull(under(free, it, "deck_id" to "d9"), it) }
        assertNull(free.scopeRefusal(null))
    }

    /** O.2a's review, the follow-up: a deck in a web writes its notes (kept in the web's file), never the web's entries. */
    @Test
    fun studyOnADeckInAWebWritesItsNotesButNotTheWeb() {
        val study = RunProfile.preset(RunProfile.STUDY, deck = "d1", deckWeb = "w1")
        assertNull(study.scopeRefusal(listOf(ScopeTargets.notes("w1"))), "its notes, in the web's file")
        assertNotNull(study.scopeRefusal(listOf(ScopeTargets.notes("w2"))), "another web's notes")
        assertNotNull(study.scopeRefusal(ScopeTargets.of("set_web_entry", JsonObject(mapOf("web_id" to JsonPrimitive("w1"))), "d1", "w1")))
        assertNotNull(study.scopeRefusal(ScopeTargets.of("remove_from_web", JsonObject(mapOf("web_id" to JsonPrimitive("w1"))), "d1", "w1")))
        assertNull(study.scopeRefusal(ScopeTargets.of("playbook_write", JsonObject(emptyMap()), "d1", "w1")))
        val read = CrewForm.read(CrewForm.Fields("dig", RunProfile.STUDY, RunBudget.CLOCK, "30", "", "d1", "w1"), priced = true, plan = false)
        assertEquals(listOf("deck:d1", "notes:web:w1"), read.profile!!.scope)
    }

    /** Every tool that changes or deletes declares what it touches: a new one cannot slip past a crew's scope. */
    @Test
    fun everyChangingToolDeclaresWhatItTouches() {
        val changing = AiTools.all.filter { ToolTiers.tiersOf(it, null).any { t -> t == ToolTier.WRITE || t == ToolTier.DESTRUCTIVE } }.map { it.name }
        assertTrue(changing.size > 50, "read ${changing.size} tools")
        val missing = changing.filter { it !in ScopeTargets.DECLARED }
        assertTrue(missing.isEmpty(), "changing tools with no scope declaration: $missing")
        val stale = ScopeTargets.DECLARED.filter { n -> AiTools.all.none { it.name == n } }
        assertTrue(stale.isEmpty(), "declared tools the catalogue no longer has: $stale")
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

    /** An answer given once the run is over says nothing in its log (B93). */
    @Test
    fun anAnswerAfterTheRunIsOverIsNotWrittenDown() = runTest {
        for (yes in listOf(true, false)) {
            val e = engine(RunBudget(RunBudget.DOLLARS, dollars = 1.0), ask = { delay(60 * 60_000); yes })
            // Asked by the root's own reading: the crew's clock ends with the run, and a question of its would be taken back.
            val reads = backgroundScope.launch { e.rootSpent(Usage(costUsd = 0.85)) }
            while (e.entries.value.none { it.state == CrewEntry.ASKED }) delay(1)
            e.close()
            reads.join()
            assertEquals(listOf(CrewEntry.ASKED), e.entries.value.filter { it.kind == CrewEntry.BUDGET }.map { it.state })
        }
    }

    /** The last agent of a run stopped before it ever began: the run is over with it, and its budget is read no more. */
    @Test
    fun aRunEndsWithAnAgentThatNeverBegan() = runTest {
        val e = engine(RunBudget(RunBudget.DOLLARS, dollars = 1.0), ask = { true })
        e.rootBusy()
        e.spawn(CrewEntry.ROOT, null, Roles.SCOUT, "look", null, "api") { CrewEngine.Outcome("never") }
        e.rootDone()
        assertEquals(1, e.cancelAll())
        delay(1)
        assertEquals("Cancelled before it began.", e.snapshot().task("t1")!!.why)
        assertTrue(e.ended)
    }
}
