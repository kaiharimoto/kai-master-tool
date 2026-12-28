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
import com.kaiharimoto.neue.ai.shutDown
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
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
        }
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
            val cues = h.ai.session!!.turns.filter { it.by == CrewCarryOn.BY }.map { it.text }
            assertEquals(if (goesOn) listOf(CrewCarryOn.WAITED, CrewCarryOn.WAITED) else emptyList(), cues, "$preset: $why")
            onMain { assertEquals(if (goesOn) null else why, h.ai.problem?.first) }
            assertTrue(h.ai.crews.waits.isEmpty())
        }
    }

    /** Stop, Ai turned off and its connection removed each end the wait. */
    @Test
    fun theWaitEndsAtAStop() = runBlocking {
        val ends = listOf<suspend (NeueHolders) -> Unit>(
            { h -> h.ai.stop() },
            { h -> h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }; h.ai.shutDown() },
            { h -> h.neue.update { it.copy(ai = it.ai.copy(connections = emptyList())) } },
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

    /** A swarm of [preset] whose orchestrator asks a question, then for a change that needs a yes, and then is done; with [fails], what its first answers end in instead. */
    private suspend fun begun(preset: String, fails: List<String> = emptyList(), waitMs: Long = 40): NeueHolders {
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
            h.ai.standsMs = 60
            h.ai.crews.waitMs = waitMs
            assertNotNull(h.ai.startCrew("Count the lanterns", RunProfile.preset(preset).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30))))
        }
        return h
    }

    private suspend fun <T> onMain(body: suspend () -> T) = withContext(Dispatchers.Main) { body() }

    private suspend fun until(check: () -> Boolean) = withTimeout(20_000) { while (!withContext(Dispatchers.Main) { check() }) delay(5) }
}
