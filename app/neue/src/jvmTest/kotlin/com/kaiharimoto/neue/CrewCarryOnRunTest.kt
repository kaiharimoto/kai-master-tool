package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewCarryOn
import com.kaiharimoto.mastertool.core.ai.crew.RunBudget
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * G1 on the app's real holders (IMPROVEMENTS #1): a crew whose root answers before its parts are done is cued by the app to
 * carry on, in the app's words, and its run ends once the root's plan marks every part done.
 */
class CrewCarryOnRunTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /**
     * A root that stops early: to its brief it answers at once; cued by the supervisor, it marks both parts done in its plan,
     * then answers.
     */
    private class Hasty : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            if (request.system.startsWith("You check")) {
                emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("{\"claims\": []}"), Usage(input = 10, output = 1)))
                return@flow
            }
            val asked = request.history.last { it.role == Role.USER && !it.isToolResults }
            val answered = request.history.last().isToolResults
            val cued = CrewCarryOn.LEAD in asked.text
            when {
                cued && !answered -> {
                    val plan = Part.ToolUse("p1", "todo_write", JsonObject(mapOf("items" to JsonArray(listOf(JsonPrimitive("[x] Part one"), JsonPrimitive("[x] Part two"))))))
                    emit(BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(plan)), Usage(input = 100, output = 10)))
                }
                cued -> emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Both parts are written."), Usage(input = 100, output = 10)))
                else -> emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("I wrote part one."), Usage(input = 100, output = 10)))
            }
        }
    }

    @Test
    fun aRootThatStopsEarlyIsCuedUntilItsPartsAreDone() = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-carry", "anthropic", model = "scripted")
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) } }
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Hasty()
        val profile = RunProfile.preset(RunProfile.FREE_HAND).copy(budget = RunBudget(RunBudget.CLOCK, minutes = 30), parts = listOf("Part one", "Part two"))
        val id = withContext(Dispatchers.Main) { h.ai.startCrew("Write the two parts.", profile) }!!
        // The run ends by itself: the crew's run is over once the plan marks both parts done.
        withTimeout(30_000) { while (h.ai.crews.budgeted(id) != null || h.ai.running) delay(50) }
        val turns = h.ai.session!!.turns
        val cues = turns.filter { it.by == CrewCarryOn.BY }
        assertEquals(1, cues.size, "one cue: " + turns.map { "${it.role}/${it.by}: ${it.text.take(60)}" })
        assertTrue(cues.single().text.startsWith(CrewCarryOn.LEAD) && cues.single().personWords.isEmpty(), "the app's words, never the person's")
        assertTrue(turns.any { it.role == Role.ASSISTANT && "Both parts are written" in it.text })
        assertTrue(h.ai.todos.all { it.startsWith("[x]") }, "${h.ai.todos}")
    }
}
