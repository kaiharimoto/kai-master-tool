package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.Assumptions
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prefs.TierPrefs
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.Confirm
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.ai.forgetEverything
import com.kaiharimoto.neue.ai.shutDown
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/** An unattended run goes on by itself (kai, 2026-12): what holds any other swarm until the person comes does not hold a night's. */
class NobodyAnswersTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    @Test
    fun whatNobodyAnswersAtNightIsGoneOnWithout() = runBlocking {
        for (preset in listOf(RunProfile.OVERNIGHT, RunProfile.FREE_HAND)) {
            val h = begun(preset)
            if (preset == RunProfile.FREE_HAND) {
                until { h.ai.question != null }
                delay(400)
                onMain { assertTrue(h.ai.running && h.ai.question != null, "it waits for the person"); h.ai.stop() }
                continue
            }
            until { !h.ai.running && h.ai.session!!.turns.last().text == "Done." }
            onMain { assertNull(h.ai.question); assertNull(h.ai.confirm) }
            val (question, card) = h.ai.session!!.turns.flatMap { it.parts }.filterIsInstance<Part.ToolResult>()
            assertEquals(Assumptions.UNANSWERED, question.content)
            assertTrue(card.isError && card.content.startsWith(Assumptions.PREFIX) && card.content != ToolTiers.DENIED, card.content)
            assertTrue(card.summary.startsWith("Nobody answered in ten minutes"), card.summary)
            assertTrue(h.neue.prefs.poolVisible, "what the card asked for is not done")
        }
    }

    /** One answered in the time it has is done, as ever. */
    @Test
    fun aCardAnsweredInTimeIsDone() = runBlocking {
        val h = begun(RunProfile.OVERNIGHT, standsMs = 15_000)
        until { h.ai.question != null }
        onMain { h.ai.question!!.reply("Left") }
        until { h.ai.confirm != null }
        onMain { assertTrue(h.neue.prefs.poolVisible); h.ai.confirm!!.reply(true) }
        until { !h.ai.running && h.ai.session!!.turns.last().text == "Done." }
        assertFalse(h.neue.prefs.poolVisible)
    }

    /**
     * Only what the night's own orchestrator asks is gone on without: another swarm's budget, asked through the same card, and a course
     * study's own call stand while its conversation is in the panel.
     */
    @Test
    fun whatOthersAskBesideItStands() = runBlocking {
        val h = begun(RunProfile.OVERNIGHT, standsMs = 15_000)
        until { h.ai.question != null }
        h.ai.standsMs = 60
        val budget = scope.async(Dispatchers.Main) { h.ai.ask(Confirm("Go on with the swarm?", "It used most of it.", action = "crew_budget")) }
        until { h.ai.confirm != null }
        delay(400)
        assertFalse(budget.isCompleted, "another swarm's budget waits for the person")
        onMain { h.ai.confirm!!.reply(true) }
        assertTrue(budget.await())
        val study = StudyRun("course-1", "d-1", "Lanterns", turns = { emptyList() })
        val call = Part.ToolUse("c9", "world_app", buildJsonObject { put("action", "delete"); put("slug", "none-such") })
        val asked = scope.async(Dispatchers.Main + study) { h.ai.host.run(call) }
        until { h.ai.confirm != null || asked.isCompleted }
        delay(400)
        assertFalse(asked.isCompleted, "a course's study waits for the person: ${if (asked.isCompleted) asked.await().content else ""}")
        onMain { h.ai.confirm!!.reply(false) }
        assertEquals(ToolTiers.DENIED, asked.await().content)
        onMain { h.ai.stop() }
    }

    /** One card is on the screen at a time. The night's own does not wait for one before it that stands until the person comes. */
    @Test
    fun aCardBehindAnotherIsGoneOnWithoutToo() = runBlocking {
        val h = begun(RunProfile.OVERNIGHT, standsMs = 15_000)
        until { h.ai.question != null }
        val budget = scope.async(Dispatchers.Main) { h.ai.ask(Confirm("Go on with the swarm?", "It used most of it.", action = "crew_budget")) }
        until { h.ai.confirm != null }
        h.ai.standsMs = 60
        onMain { h.ai.question!!.reply("Left") }
        until { !h.ai.running && h.ai.session!!.turns.last().text == "Done." }
        val card = h.ai.session!!.turns.flatMap { it.parts }.filterIsInstance<Part.ToolResult>().last()
        assertTrue(card.isError && card.content.startsWith(Assumptions.PREFIX), card.content)
        assertTrue(h.neue.prefs.poolVisible, "what the card asked for is not done")
        onMain { assertEquals("Go on with the swarm?", h.ai.confirm?.title); assertFalse(budget.isCompleted); h.ai.confirm!!.reply(true) }
        assertTrue(budget.await())
    }

    /**
     * As a run ends its own cards go, the one behind another's too, and nobody else's: the other swarm was answered no, and stopped by
     * itself. Ai turned off, every card goes.
     */
    @Test
    fun aRunThatEndsTakesItsOwnCardsAlone() = runBlocking {
        val h = begun(RunProfile.FREE_HAND)
        until { h.ai.question != null }
        val id = h.ai.session!!.id
        fun asks(title: String) = scope.async(Dispatchers.Main) { h.ai.ask(Confirm(title, "", action = "made-up")) }
        val budget = asks("Go on with the swarm?")
        until { h.ai.confirm != null }
        val own = scope.async(Dispatchers.Main + RootCall(id)) { h.ai.ask(Confirm("Its own", "", action = "made-up")) }
        val schedule = asks("Run this on a schedule?")
        delay(200)
        onMain { h.ai.stop() }
        until { own.isCompleted }
        assertFalse(own.await())
        onMain { assertEquals("Go on with the swarm?", h.ai.confirm?.title); assertFalse(budget.isCompleted); h.ai.confirm!!.reply(true) }
        assertTrue(budget.await())
        until { h.ai.confirm != null }
        onMain { assertEquals("Run this on a schedule?", h.ai.confirm!!.title); h.ai.shutDown() }
        assertFalse(schedule.await())
        onMain { assertNull(h.ai.confirm) }
    }

    /** What an ordinary conversation's run must ask first is that run's own, and goes with it. */
    @Test
    fun whatAnOrdinaryRunAsksGoesWithIt() = runBlocking {
        val h = begun(null)
        until { h.ai.question != null }
        onMain { h.ai.question!!.reply("Left") }
        until { h.ai.confirm != null }
        // As a command-line app's call has it, which is no part of the run's own job.
        val beside = scope.async(Dispatchers.Main) { h.ai.host.run(Part.ToolUse("c9", "set_setting", buildJsonObject { put("key", "poolVisible"); put("value", false) })) }
        delay(200)
        onMain { assertFalse(beside.isCompleted); h.ai.stop(); assertNull(h.ai.confirm) }
        assertTrue(beside.await().isError)
        delay(200)
        onMain { assertNull(h.ai.confirm, "none comes up after it"); assertTrue(h.neue.prefs.poolVisible) }
    }

    /** Another conversation opened during the wait does not end the run: it is cued once its own is in the panel again. */
    @Test
    fun theWaitOutlastsAnotherConversation() = runBlocking {
        val h = begun(RunProfile.OVERNIGHT, listOf("Too many requests"))
        val id = h.ai.session!!.id
        until { id in h.ai.crews.waits }
        onMain { h.ai.newChat() }
        delay(2_500)
        assertNotNull(h.ai.crews.budgeted(id), "it waits on")
        onMain { h.ai.open(id) }
        until { !h.ai.running && h.ai.session?.turns?.lastOrNull()?.text == "Done." }
        assertEquals(listOf(CrewCarryOn.WAITED), h.ai.session!!.turns.filter { it.by == CrewCarryOn.BY && it.text == CrewCarryOn.WAITED }.map { it.text })
    }

    /** A provider that never answers ends the run after so many waits in a row. */
    @Test
    fun aProviderSilentForADayEndsIt() = runBlocking {
        val h = begun(RunProfile.OVERNIGHT, List(9) { "Too many requests" })
        h.ai.crews.waitsMost = 2
        val id = h.ai.session!!.id
        until { h.ai.crews.budgeted(id) == null }
        assertEquals(2, h.ai.session!!.turns.count { it.by == CrewCarryOn.BY })
        until { h.ai.crews.of(id).snapshot().overWhy == CrewCarryOn.SILENT }
    }

    /** A provider at its limit is waited for at night, and the run goes on; another swarm ends there, as one does whose account has nothing left. */
    @Test
    fun aProviderAtItsLimitIsWaitedForAtNight() = runBlocking {
        val limit = "Usage limit reached, resets at 3am"
        for ((preset, why, goesOn) in listOf(
            Triple(RunProfile.OVERNIGHT, limit, true),
            Triple(RunProfile.FREE_HAND, limit, false),
            Triple(RunProfile.OVERNIGHT, "Your credit balance is too low", false),
            Triple(RunProfile.OVERNIGHT, "The request is not one this model takes", false),
        )) {
            val h = begun(preset, listOf(why, why))
            val id = h.ai.session!!.id
            if (goesOn) until { !h.ai.running && h.ai.session!!.turns.last().text == "Done." }
            until { h.ai.crews.budgeted(id) == null }
            val cues = h.ai.session!!.turns.filter { it.by == CrewCarryOn.BY && it.text == CrewCarryOn.WAITED }.map { it.text }
            assertEquals(if (goesOn) listOf(CrewCarryOn.WAITED, CrewCarryOn.WAITED) else emptyList(), cues, "$preset: $why")
            onMain { assertEquals(if (goesOn) null else why, h.ai.problem?.first) }
            assertTrue(h.ai.crews.waits.isEmpty())
        }
    }

    /** Stop, Ai turned off, its connection removed and everything forgotten (B1400) each end the wait. */
    @Test
    fun theWaitEndsAtAStop() = runBlocking {
        val ends = listOf<suspend (NeueHolders) -> Unit>(
            { h -> h.ai.stop() },
            { h -> h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }; h.ai.shutDown() },
            { h -> h.neue.update { it.copy(ai = it.ai.copy(connections = emptyList())) } },
            // With another conversation in the panel, whose Stop is not this one's.
            { h -> h.ai.newChat(); h.ai.forgetEverything() },
        )
        for ((n, ending) in ends.withIndex()) {
            val h = begun(RunProfile.OVERNIGHT, listOf("Too many requests"), waitMs = 600_000)
            val id = h.ai.session!!.id
            until { id in h.ai.crews.waits }
            onMain { assertNotNull(h.ai.crews.budgeted(id)); ending(h) }
            until { id !in h.ai.crews.waits && h.ai.crews.budgeted(id) == null }
            assertTrue(h.ai.session?.turns.orEmpty().none { it.by == CrewCarryOn.BY }, "$n")
        }
    }

    /** A swarm of [preset], or an ordinary conversation where that is null, whose orchestrator asks a question, then for a change that needs a yes, and then is done; with [fails], what its first answers end in instead. */
    private suspend fun begun(preset: String?, fails: List<String> = emptyList(), waitMs: Long = 40, standsMs: Long = 60): NeueHolders {
        val h = TestHolders.make(scope)
        val asks = listOf(
            Part.ToolUse("c1", "ask_user", buildJsonObject { put("question", "Which lantern first?"); putJsonArray("options") { add("Left"); add("Right") } }),
            Part.ToolUse("c2", "set_setting", buildJsonObject { put("key", "poolVisible"); put("value", false) }),
        )
        val model = object : ModelBackend {
            override val runsOwnLoop = false
            private var asked = 0
            override fun turn(request: TurnRequest) = flow {
                fails.getOrNull(asked++)?.let { return@flow emit(BackendEvent.Failed(it)) }
                if (fails.isNotEmpty()) return@flow emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."), Usage(1, 1)))
                val step = request.history.count { it.isToolResults }
                emit(
                    if (step < asks.size) BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(asks[step])), Usage(1, 1))
                    else BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Done."), Usage(1, 1)),
                )
            }
        }
        val conn = AiConnection("c", "anthropic", model = "scripted")
        onMain {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = false, connections = listOf(conn), active = conn.id, tiers = it.ai.tiers.copy(write = TierPrefs.ASK))) }
            h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to model
            h.ai.standsMs = standsMs
            h.ai.crews.waitMs = waitMs
            if (preset == null) h.ai.send("Count the lanterns") else assertNotNull(h.ai.startCrew("Count the lanterns", RunProfile.preset(preset).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30))))
        }
        return h
    }

    private suspend fun <T> onMain(body: suspend () -> T) = withContext(Dispatchers.Main) { body() }

    private suspend fun until(check: () -> Boolean) = withTimeout(20_000) { while (!withContext(Dispatchers.Main) { check() }) delay(5) }
}
